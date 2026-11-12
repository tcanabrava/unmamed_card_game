//! Local sequential campaign unlocks. A failed write never claims a saved unlock.
use crate::prelude::*;
use ht_core::{data::EndingCause, game::Nationality};
use serde::{Deserialize, Serialize};
use std::{
    io::Write,
    path::{Path, PathBuf},
};

#[derive(Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Record {
    version: u32,
    completed: u8,
}
#[derive(Default)]
pub(crate) struct CampaignProgress {
    path: Option<PathBuf>,
    pub completed: u8,
    pub error: Option<UiText>,
    attempted: Option<(u64, Nationality)>,
}
impl CampaignProgress {
    pub fn load(path: PathBuf) -> Self {
        let mut progress = Self {
            path: Some(path.clone()),
            ..default()
        };
        match std::fs::read(path) {
            Ok(bytes) => match serde_json::from_slice::<Record>(&bytes) {
                Ok(r) if r.version==1 && r.completed<=4 => progress.completed=r.completed,
                _ => progress.error=Some("@ui-campaign_progress-campaign-progress-could-not-be-read-the-file-has-been-kept-the-first-nationality-rema".into()),
            },
            Err(e) if e.kind()==std::io::ErrorKind::NotFound => {},
            Err(e) => progress.error=Some(msg("core-ui-campaign_progress-cannot-read-campaign-progress").arg("e", e.to_string())),
        }
        progress
    }
    pub fn retry(&mut self) {
        self.attempted = None;
    }
    pub fn available(&self, n: Nationality) -> bool {
        n.index() <= self.completed as usize
    }
    fn write(path: &Path, completed: u8) -> Result<(), UiText> {
        if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let temporary = path.with_extension(format!("tmp-{}", std::process::id()));
        let result = (|| {
            let mut f = std::fs::File::create(&temporary).map_err(|e| e.to_string())?;
            serde_json::to_writer(
                &mut f,
                &Record {
                    version: 1,
                    completed,
                },
            )
            .map_err(|e| e.to_string())?;
            f.flush().map_err(|e| e.to_string())?;
            f.sync_all().map_err(|e| e.to_string())?;
            std::fs::rename(&temporary, path).map_err(|e| e.to_string())
        })();
        if result.is_err() {
            let _ = std::fs::remove_file(temporary);
        }
        result.map_err(UiText::from)
    }
    pub fn needs_record(&self, game: &Game) -> bool {
        matches!(
            game.phase,
            Phase::GameOver {
                cause: EndingCause::Graduated,
                ..
            }
        ) && game
            .nationality
            .is_some_and(|n| self.attempted != Some((game.seed, n)))
    }
    pub fn record(&mut self, game: &Game) -> Result<Option<UiText>, UiText> {
        if !matches!(
            game.phase,
            Phase::GameOver {
                cause: EndingCause::Graduated,
                ..
            }
        ) {
            return Ok(None);
        }
        let Some(nationality) = game.nationality else {
            return Ok(None);
        };
        if self.attempted == Some((game.seed, nationality)) {
            return Ok(None);
        }
        self.attempted = Some((game.seed, nationality));
        if self.error.is_some() {
            return Err("@ui-campaign_progress-campaign-progress-is-unreadable-it-has-not-been-overwritten".into());
        }
        // Finishing a locked imported run cannot skip an earlier nationality.
        if nationality.index() != self.completed as usize {
            return Ok(None);
        }
        let completed = self.completed + 1;
        if let Some(path) = &self.path {
            Self::write(path, completed)?;
        } else {
            return Err("@ui-campaign_progress-no-campaign-progress-file-is-configured".into());
        }
        self.completed = completed;
        Ok(Some(if completed == 4 {
            "@ui-campaign_progress-all-four-fictional-nationalities-completed-thank-you-for-seeing-the-same-city-from-fo".into()
        } else {
            msg("core-ui-campaign_progress-is-now-unlocked-your-campaign-progress-has-been-saved").arg("v0", &(Nationality::ALL[completed as usize].profile().country))
        }))
    }
}
pub(crate) fn update_campaign_progress(
    mut chooser: ResMut<RunChooser>,
    mut state: ResMut<UiState>,
) {
    if !matches!(
        state.game.phase,
        Phase::GameOver {
            cause: EndingCause::Graduated,
            ..
        }
    ) {
        return;
    }
    if !chooser.progress.needs_record(&state.game) {
        return;
    }
    if let Some(message) = match chooser.progress.record(&state.game) {
        Ok(m) => m,
        Err(e) => Some(msg("core-ui-campaign_progress-could-not-save-campaign-unlock-open-new-game-to-retry").arg("e", e.to_string())),
    } {
        state.notice(message);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn graduation_unlocks_in_order_and_survives_reload_but_losses_do_not() {
        let dir = std::env::temp_dir().join(format!("ht_progress_{}", std::process::id()));
        let path = dir.join("progress.json");
        let _ = std::fs::remove_dir_all(&dir);
        let data = Arc::new(
            GameData::load(Path::new(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../assets/data"
            )))
            .unwrap(),
        );
        let mut p = CampaignProgress::load(path.clone());
        for (index, n) in Nationality::ALL.into_iter().enumerate() {
            assert!(p.available(n));
            if index < 3 {
                assert!(!p.available(Nationality::ALL[index + 1]));
            }
            let mut g = Game::new_campaign(data.clone(), index as u64, n).unwrap();
            g.phase = Phase::GameOver {
                cause: EndingCause::Broke,
                text: String::new(),
            };
            assert!(p.record(&g).unwrap().is_none());
            assert_eq!(p.completed, index as u8);
            g.phase = Phase::GameOver {
                cause: EndingCause::Graduated,
                text: String::new(),
            };
            assert!(p.record(&g).unwrap().is_some());
            p = CampaignProgress::load(path.clone());
            assert_eq!(p.completed, index as u8 + 1);
        }
        let _ = std::fs::remove_dir_all(dir);
    }
    #[test]
    fn corrupt_progress_is_preserved() {
        let path = std::env::temp_dir().join(format!("ht_corrupt_progress_{}", std::process::id()));
        std::fs::write(&path, b"broken").unwrap();
        let p = CampaignProgress::load(path.clone());
        assert!(p.error.is_some());
        assert_eq!(std::fs::read(&path).unwrap(), b"broken");
        std::fs::remove_file(path).unwrap();
    }
}

#[cfg(test)]
mod write_failure_tests {
    use super::*;
    #[test]
    fn failed_unlock_write_does_not_advance_and_can_be_retried() {
        let dir = std::env::temp_dir().join(format!("ht_progress_failure_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("run.progress.json");
        let temporary = path.with_extension(format!("tmp-{}", std::process::id()));
        std::fs::create_dir(&temporary).unwrap();
        let data = Arc::new(
            GameData::load(Path::new(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../assets/data"
            )))
            .unwrap(),
        );
        let mut g = Game::new_campaign(data, 7, Nationality::Avelune).unwrap();
        g.phase = Phase::GameOver {
            cause: EndingCause::Graduated,
            text: String::new(),
        };
        let mut progress = CampaignProgress::load(path.clone());
        assert!(progress.record(&g).is_err());
        assert_eq!(progress.completed, 0);
        assert!(!path.exists());
        std::fs::remove_dir(temporary).unwrap();
        progress.retry();
        assert!(progress.record(&g).unwrap().is_some());
        assert_eq!(CampaignProgress::load(path).completed, 1);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
