//! Optional data-driven resource presets. Normal inherits config.json.
use super::Config;
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, path::Path};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct DifficultyPreset {
    pub start_money: i32,
    pub start_grades: i32,
    pub start_social: i32,
    pub allowance: i32,
}
impl DifficultyPreset {
    fn base(config: &Config) -> Self {
        Self {
            start_money: config.start_money,
            start_grades: config.start_grades,
            start_social: config.start_social,
            allowance: config.allowance,
        }
    }
    pub(super) fn apply(self, config: &mut Config) {
        config.start_money = self.start_money;
        config.start_grades = self.start_grades;
        config.start_social = self.start_social;
        config.allowance = self.allowance;
    }
    pub fn starting_summary(self) -> String {
        format!(
            "Start €{} · grades {} · social {}",
            self.start_money, self.start_grades, self.start_social
        )
    }
    pub fn support_summary(self, interval: u32) -> String {
        format!("€{} from home every {interval} rounds", self.allowance)
    }
}
#[derive(Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Overrides {
    start_money: Option<i32>,
    start_grades: Option<i32>,
    start_social: Option<i32>,
    allowance: Option<i32>,
}
pub(super) fn load_presets(
    directory: &Path,
    config: &Config,
) -> Result<BTreeMap<String, DifficultyPreset>, Vec<String>> {
    let path = directory.join("difficulties.json");
    let overrides: BTreeMap<String, Overrides> = match std::fs::read(&path) {
        Ok(bytes) => serde_json::from_slice(&bytes)
            .map_err(|error| vec![format!("difficulties.json: {error}")])?,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Ok(["easy", "normal", "hard"]
                .into_iter()
                .map(|id| (id.into(), DifficultyPreset::base(config)))
                .collect());
        }
        Err(error) => return Err(vec![format!("difficulties.json: {error}")]),
    };
    let mut errors = Vec::new();
    let mut presets = BTreeMap::new();
    if overrides.len() != 3
        || ["easy", "normal", "hard"]
            .iter()
            .any(|id| !overrides.contains_key(*id))
    {
        errors.push("difficulties.json: expected exactly easy, normal and hard presets".into());
    }
    for (id, values) in overrides {
        let mut preset = DifficultyPreset::base(config);
        if let Some(value) = values.start_money {
            preset.start_money = value;
        }
        if let Some(value) = values.start_grades {
            preset.start_grades = value;
        }
        if let Some(value) = values.start_social {
            preset.start_social = value;
        }
        if let Some(value) = values.allowance {
            preset.allowance = value;
        }
        if preset.start_money < 0
            || preset.allowance < 0
            || (!(0..=20).contains(&preset.start_grades)
                || preset.start_grades <= config.expel_grades)
            || !(1..=10).contains(&preset.start_social)
        {
            errors.push(format!("difficulties.json: {id}: invalid starting resources (money/support >= 0, grades above expulsion through 20, social 1..10)"));
        }
        presets.insert(id, preset);
    }
    if errors.is_empty() {
        Ok(presets)
    } else {
        Err(errors)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Game, GameData};
    use std::sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    };
    const DATA: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/data");
    struct Directory(std::path::PathBuf);
    impl Directory {
        fn new() -> Self {
            static NEXT: AtomicU64 = AtomicU64::new(0);
            let directory = std::env::temp_dir().join(format!(
                "ht_presets_{}_{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            std::fs::create_dir_all(&directory).unwrap();
            Self(directory)
        }
        fn write(&self, json: &str) {
            std::fs::write(self.0.join("difficulties.json"), json).unwrap();
        }
    }
    impl Drop for Directory {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
    fn config() -> Config {
        serde_json::from_str(include_str!("../../../../assets/data/config.json")).unwrap()
    }
    #[test]
    fn missing_presets_keep_custom_base_resources_for_every_difficulty() {
        let directory = Directory::new();
        let mut base = config();
        base.start_money = 321;
        let presets = load_presets(&directory.0, &base).unwrap();
        for preset in presets.values() {
            assert_eq!(*preset, DifficultyPreset::base(&base));
        }
    }
    #[test]
    fn partial_overrides_inherit_base_values_and_normal_is_not_hardcoded() {
        let directory = Directory::new();
        directory.write(r#"{"easy":{"start_money":1400},"normal":{},"hard":{"allowance":80}}"#);
        let mut base = config();
        base.start_money = 777;
        base.start_social = 6;
        let presets = load_presets(&directory.0, &base).unwrap();
        assert_eq!(presets["normal"], DifficultyPreset::base(&base));
        assert_eq!(presets["easy"].start_money, 1400);
        assert_eq!(presets["easy"].start_social, 6);
        assert_eq!(presets["hard"].start_money, 777);
        assert_eq!(presets["hard"].allowance, 80);
    }
    #[test]
    fn invalid_or_misspelled_presets_are_rejected() {
        let directory = Directory::new();
        for json in [
            r#"{"easy":{},"normal":{}}"#,
            r#"{"easy":{"start_money":-1},"normal":{},"hard":{}}"#,
            r#"{"easy":{},"normal":{},"hard":{"start_grades":0}}"#,
            r#"{"easy":{},"normal":{},"hard":{"start_social":11}}"#,
            r#"{"easy":{},"normal":{},"hard":{"allowance":-1}}"#,
            r#"{"easy":{"starting_money":1000},"normal":{},"hard":{}}"#,
        ] {
            directory.write(json);
            assert!(load_presets(&directory.0, &config()).is_err(), "{json}");
        }
    }
    #[test]
    fn shipped_presets_reach_actual_new_runs_and_normal_retains_base_rules() {
        let mut presets = Vec::new();
        for difficulty in ["easy", "normal", "hard"] {
            let data = Arc::new(GameData::load_difficulty(DATA, difficulty).unwrap());
            let preset = data.difficulty_presets[difficulty];
            assert_eq!(
                data.difficulty_presets["normal"],
                DifficultyPreset::base(&config()),
                "the Normal preview must retain base resources even when another difficulty is loaded"
            );
            let game = Game::new(data.clone(), 1867);
            assert_eq!(game.student.money, preset.start_money);
            assert!(
                game.memories[0]
                    .answer
                    .contains(&format!("€{}", preset.start_money))
            );
            assert_eq!(game.student.grades, preset.start_grades);
            assert_eq!(game.student.social, preset.start_social);
            assert_eq!(data.config.allowance, preset.allowance);
            assert_eq!(data.config.deadline_rounds, config().deadline_rounds);
            assert_eq!(data.config.police_die, config().police_die);
            assert_eq!(
                data.maps[0].navigation.as_ref().unwrap().metres_per_point,
                750
            );
            presets.push(preset);
        }
        assert_eq!(presets[1], DifficultyPreset::base(&config()));
        for pair in presets.windows(2) {
            assert!(
                pair[0].start_money > pair[1].start_money
                    && pair[0].start_grades > pair[1].start_grades
                    && pair[0].start_social > pair[1].start_social
                    && pair[0].allowance > pair[1].allowance
            );
        }
    }
    #[test]
    fn support_is_paid_once_on_the_existing_schedule_for_each_preset() {
        for difficulty in ["easy", "normal", "hard"] {
            let mut data = GameData::load_difficulty(DATA, difficulty).unwrap();
            for season in &mut data.seasons {
                season.periodic = None;
            }
            for housing in &mut data.config.housing {
                housing.per_round.clear();
            }
            let interval = data.config.rent_interval;
            let allowance = data.config.allowance;
            let mut game = Game::new(Arc::new(data), 1867);
            game.student.rent = 0;
            game.round = interval - 2;
            let money = game.student.money;
            game.start_round();
            assert_eq!(game.student.money, money);
            game.start_round();
            assert_eq!(game.student.money, money + allowance);
            game.start_round();
            assert_eq!(game.student.money, money + allowance);
        }
    }
}
