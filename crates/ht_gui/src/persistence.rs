//! Explicit single-slot saves. Resume validates everything before replacing a run.
use crate::prelude::*;
use serde::{Deserialize, Serialize};
use std::{
    io::{Read, Write},
    path::PathBuf,
};
const LIMIT: u64 = 16 * 1024 * 1024;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SavedRun {
    version: u32,
    game: ht_core::game::GameSave,
    exploration: ExplorationSave,
    view: SavedView,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SavedView {
    inspected: Option<String>,
    picked: Option<usize>,
    selected: Vec<usize>,
    filter: PlaceFilter,
    #[serde(default)]
    extra_filters: BTreeSet<PlaceFilter>,
    page: usize,
    focus: [f32; 2],
    zoom: f32,
    log: VecDeque<UiText>,
}
#[derive(Resource, Default)]
pub(crate) struct SaveSession {
    pub path: PathBuf,
    pub data_dir: PathBuf,
}
impl SaveSession {
    pub fn new(path: PathBuf, data_dir: PathBuf) -> Self {
        Self { path, data_dir }
    }
    pub fn default_path() -> PathBuf {
        std::env::var_os("XDG_STATE_HOME")
            .filter(|s| !s.is_empty())
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/state")))
            .unwrap_or_else(std::env::temp_dir)
            .join("hostile-takeover/run.json")
    }
    pub fn has_save(&self) -> bool {
        self.path.is_file()
    }
    fn read(&self) -> Result<SavedRun, UiText> {
        let file =
            std::fs::File::open(&self.path).map_err(|e| msg("core-ui-persistence-cannot-open-saved-run").arg("e", e.to_string()))?;
        let mut bytes = Vec::new();
        file.take(LIMIT + 1)
            .read_to_end(&mut bytes)
            .map_err(|e| e.to_string())?;
        if bytes.len() as u64 > LIMIT {
            return Err(msg("ui-persistence-saved-run-is-too-large"));
        }
        let save: SavedRun = serde_json::from_slice(&bytes)
            .map_err(|_| msg("ui-persistence-saved-run-is-corrupt-or-uses-an-unsupported-format").to_string())?;
        if save.version != 1 {
            return Err(msg("ui-persistence-unsupported-saved-run-version"));
        }
        Ok(save)
    }
    pub fn resume_label(&self) -> UiText {
        self.read()
            .map(|s| {
                msg("core-ui-persistence-resume-round").arg("v0", s.game.round()).arg("v1", if ["easy", "normal", "hard"].contains(&s.game.difficulty()) {
                        s.game.difficulty()
                    } else {
                        "custom"
                    })
            })
            .unwrap_or(msg("ui-persistence-resume-saved-run"))
    }
    pub fn save(
        &self,
        state: &UiState,
        exploration: &Exploration,
        camera: &CameraControl,
    ) -> Result<(), UiText> {
        if exploration.player.is_none() || exploration.bounds().is_none() {
            return Err(msg("ui-persistence-the-map-is-still-loading-try-saving-again-shortly"));
        }
        let save = SavedRun {
            version: 1,
            game: state.game.snapshot()?,
            exploration: exploration.export_save(),
            view: SavedView {
                inspected: state.inspected.clone(),
                picked: state.picked,
                selected: state.selected.clone(),
                filter: state.finder.filter,
                extra_filters: state.finder.extra_filters.clone(),
                page: state.finder.page,
                focus: camera.focus.to_array(),
                zoom: camera.zoom,
                log: state.log.clone(),
            },
        };
        if let Some(parent) = self.path.parent().filter(|p| !p.as_os_str().is_empty()) {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let filename = self
            .path
            .file_name()
            .ok_or(msg("ui-persistence-invalid-save-filename"))?
            .to_string_lossy();
        let temporary = self
            .path
            .with_file_name(format!(".{filename}.tmp-{}", std::process::id()));
        let result = (|| {
            let mut file = std::fs::File::create(&temporary).map_err(|e| e.to_string())?;
            serde_json::to_writer(&mut file, &save).map_err(|e| e.to_string())?;
            file.flush().map_err(|e| e.to_string())?;
            file.sync_all().map_err(|e| e.to_string())?;
            std::fs::rename(&temporary, &self.path).map_err(|e| e.to_string())
        })();
        if result.is_err() {
            let _ = std::fs::remove_file(temporary);
        }
        result.map_err(UiText::from)
    }
    pub fn resume(
        &self,
        state: &mut UiState,
        exploration: &mut Exploration,
        camera: &mut CameraControl,
    ) -> Result<(), UiText> {
        let save = self.read()?;
        let data = Arc::new(
            GameData::load_difficulty(&self.data_dir, save.game.difficulty()).map_err(|e| {
                msg("core-ui-persistence-cannot-load-saved-run-s-data").arg("v0", e.first().map(String::as_str).unwrap_or("invalid data"))
            })?,
        );
        for map in &data.maps {
            if city_bytes(ht_terrain::baked::map_fingerprint(map)).is_none() {
                return Err(
                    msg("ui-persistence-saved-map-is-not-included-in-this-build-rebuild-with-the-same-data-set"),
                );
            }
        }
        let game = save.game.restore(data.clone())?;
        let cities: BTreeSet<&str> = game
            .data
            .maps
            .iter()
            .map(|m| m.city.as_ref().unwrap_or(&m.id).as_str())
            .collect();
        let fog = save
            .exploration
            .restore(game.seed, &cities, exploration.revision + 1)?;
        let view = save.view;
        if view
            .inspected
            .as_ref()
            .is_some_and(|id| game.map().node(id).is_none())
            || view.picked.is_some_and(|i| i >= game.hand.len())
            || view.selected.len() > data.config.max_modifiers
            || view.selected.iter().any(|i| *i >= game.hand.len())
            || !view.zoom.is_finite()
            || !(MIN_ZOOM..=MAX_ZOOM).contains(&view.zoom)
            || view.focus.iter().any(|v| !v.is_finite() || v.abs() > 1e7)
            || view.log.len() > LOG_KEEP
        {
            return Err(msg("ui-persistence-invalid-saved-view-state"));
        }
        state.data = data;
        // Whoever comes back knows the way around.
        state.skip_opening = game.story_page >= 3;
        state.game = game;
        state.inspected = view.inspected;
        state.picked = view.picked;
        state.selected = view.selected;
        state.finder = PlaceFinder {
            filter: view.filter,
            extra_filters: view.extra_filters,
            page: view.page,
            focus: None,
        };
        state.log = view.log;
        state.pull_log();
        state.recenter = false;
        state.turn_marker = (state.game.round, state.game.map_index);
        state.touch();
        *exploration = fog;
        *camera = CameraControl {
            focus: Vec2::from(view.focus),
            zoom: view.zoom,
            ..default()
        };
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    struct Directory(PathBuf);
    impl Drop for Directory {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
    fn setup(label: &str) -> (UiState, Exploration, CameraControl, SaveSession, Directory) {
        let root = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."));
        let data_dir = root.join("assets/data");
        let data = Arc::new(GameData::load_difficulty(&data_dir, "hard").unwrap());
        let mut game = Game::new(data.clone(), 1867);
        game.phase = Phase::Move { steps: 6 };
        game.set_travel_mode(ht_core::data::TravelMode::Transit)
            .unwrap();
        let mut state = UiState {
            game,
            data,
            inspected: Some("place_paris".into()),
            finder: PlaceFinder {
                filter: PlaceFilter::Housing,
                extra_filters: BTreeSet::from([PlaceFilter::Study]),
                page: 2,
                focus: None,
            },
            dirty: true,
            map_dirty: true,
            log: VecDeque::from(["Saved history".into()]),
            selected: vec![],
            picked: Some(0),
            last_size: Vec2::ZERO,
            recenter: false,
            turn_marker: (1, 0),
            skip_opening: false,
        };
        state.pull_log();
        let real =
            ht_terrain::real::RealCity::load(&root.join("real_maps/luxembourg.json")).unwrap();
        let bounds = MapBounds {
            min: Vec2::new(
                real.origin[0],
                -real.origin[1] - (real.height - 1) as f32 * real.step,
            ),
            max: Vec2::new(
                real.origin[0] + (real.width - 1) as f32 * real.step,
                -real.origin[1],
            ),
        };
        let mut fog = Exploration::default();
        let player = world(state.game.map().node(&state.game.position).unwrap().pos);
        fog.reveal(
            1867,
            "luxembourg".into(),
            bounds,
            player + Vec2::new(0., 800.),
        );
        fog.reveal(1867, "luxembourg".into(), bounds, player);
        let camera = CameraControl {
            focus: player + Vec2::new(20., 40.),
            zoom: 0.7,
            ..default()
        };
        let directory = Directory(std::env::temp_dir().join(format!(
            "ht_save_{}_{}",
            std::process::id(),
            label
        )));
        let session = SaveSession::new(directory.0.join("run.json"), data_dir);
        (state, fog, camera, session, directory)
    }
    #[test]
    fn save_resume_preserves_difficulty_rng_fog_and_view() {
        let (mut state, mut fog, mut camera, session, _directory) = setup("roundtrip");
        let game = serde_json::to_vec(&state.game.snapshot().unwrap()).unwrap();
        let pixels = fog.pixels();
        let focus = camera.focus;
        session.save(&state, &fog, &camera).unwrap();
        assert!(session.resume_label().contains("hard"));
        state.restart(Arc::new(GameData::load(&session.data_dir).unwrap()), 7);
        fog.reset_run();
        camera.focus = Vec2::ZERO;
        let revision = fog.revision;
        session.resume(&mut state, &mut fog, &mut camera).unwrap();
        assert_eq!(state.game.data.difficulty, "hard");
        assert_eq!(state.game.map().nodes.len(), 150);
        assert_eq!(state.game.travel_mode, ht_core::data::TravelMode::Transit);
        assert_eq!(
            game,
            serde_json::to_vec(&state.game.snapshot().unwrap()).unwrap()
        );
        assert_eq!(fog.pixels(), pixels);
        assert!(fog.revision > revision);
        assert_eq!(camera.focus, focus);
        assert_eq!(camera.zoom, 0.7);
        assert_eq!(state.inspected.as_deref(), Some("place_paris"));
        assert_eq!(state.finder.filter, PlaceFilter::Housing);
        assert!(state.finder.active(PlaceFilter::Study));
        assert_eq!(state.finder.page, 2);
        assert_eq!(state.picked, Some(0));
        assert!(state.log.iter().any(|l| l == "Saved history"));
    }
    #[test]
    fn malformed_view_or_fog_does_not_replace_the_current_run() {
        let (mut state, mut fog, mut camera, session, _directory) = setup("invalid");
        session.save(&state, &fog, &camera).unwrap();
        let original = std::fs::read(&session.path).unwrap();
        let data = state.data.clone();
        let revision = fog.revision;
        let focus = camera.focus;
        let mut payload: serde_json::Value = serde_json::from_slice(&original).unwrap();
        payload["view"]["picked"] = serde_json::json!(99999);
        std::fs::write(&session.path, serde_json::to_vec(&payload).unwrap()).unwrap();
        assert!(session.resume(&mut state, &mut fog, &mut camera).is_err());
        assert!(Arc::ptr_eq(&data, &state.data));
        assert_eq!(fog.revision, revision);
        assert_eq!(camera.focus, focus);
        let mut payload: serde_json::Value = serde_json::from_slice(&original).unwrap();
        payload["exploration"]["memories"]["luxembourg"]["visited"] = serde_json::json!([]);
        std::fs::write(&session.path, serde_json::to_vec(&payload).unwrap()).unwrap();
        assert!(session.resume(&mut state, &mut fog, &mut camera).is_err());
        assert!(Arc::ptr_eq(&data, &state.data));
        assert_eq!(fog.revision, revision);
    }
    #[test]
    fn failed_write_keeps_the_previous_save_intact() {
        let (state, fog, camera, session, _directory) = setup("atomic");
        session.save(&state, &fog, &camera).unwrap();
        let old = std::fs::read(&session.path).unwrap();
        let name = session.path.file_name().unwrap().to_string_lossy();
        let temporary = session
            .path
            .with_file_name(format!(".{name}.tmp-{}", std::process::id()));
        std::fs::create_dir(&temporary).unwrap();
        assert!(session.save(&state, &fog, &camera).is_err());
        assert_eq!(std::fs::read(&session.path).unwrap(), old);
    }
}
