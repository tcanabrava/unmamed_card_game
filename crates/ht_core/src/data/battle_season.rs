//! Combat difficulty follows completed chapters, independently of city weather.
use super::{Enemy, GameData};
use ht_battle::Pressure;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BattleSeason {
    #[default]
    Summer,
    Winter,
    Spring,
    Autumn,
}

impl BattleSeason {
    pub const ALL: [Self; 4] = [Self::Summer, Self::Winter, Self::Spring, Self::Autumn];

    pub fn chapter(self) -> usize {
        Self::ALL.iter().position(|&s| s == self).unwrap()
    }

    pub fn id(self) -> &'static str {
        match self {
            Self::Summer => "summer",
            Self::Winter => "winter",
            Self::Spring => "spring",
            Self::Autumn => "autumn",
        }
    }
}

impl std::str::FromStr for BattleSeason {
    type Err = String;

    fn from_str(id: &str) -> Result<Self, String> {
        Self::ALL.into_iter().find(|s| s.id() == id).ok_or_else(|| {
            format!("Unknown season '{id}'. Choose summer, winter, spring or autumn.")
        })
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct BattleProfile {
    pub season: BattleSeason,
    pub resolve_bonus: i32,
    pub minimum_resolve: i32,
    pub pressure: Pressure,
    pub reinforce: bool,
    pub course_perk: bool,
    pub draft: BTreeMap<String, String>,
}

impl BattleProfile {
    pub fn pressure_for(&self, enemy: &Enemy) -> Pressure {
        let mut pressure = self.pressure;
        if enemy.passive == ht_battle::Passive::Review {
            // Three guaranteed plays plus Viva left almost no winning deals.
            // Keep the d4 high rolls, but let the boss roll a two.
            pressure.minimum_reply = pressure.minimum_reply.min(2);
        }
        pressure
    }

    pub fn resolve(&self, enemy: &Enemy) -> i32 {
        // The supervisor already has a second phase and the highest base health.
        if enemy.passive == ht_battle::Passive::Review {
            return enemy.resolve;
        }
        enemy
            .resolve
            .saturating_add(self.resolve_bonus)
            .max(self.minimum_resolve)
    }
}

impl GameData {
    pub fn battle_profile(&self, chapter: usize) -> &BattleProfile {
        &self.battle_seasons[chapter.min(BattleSeason::ALL.len() - 1)]
    }

    pub(super) fn validate_battle_seasons(&self, errs: &mut Vec<String>) {
        if self
            .battle_seasons
            .iter()
            .map(|p| p.season)
            .ne(BattleSeason::ALL)
        {
            errs.push(
                "battle_seasons.json: expected summer, winter, spring, autumn in order".into(),
            );
        }
        for profile in &self.battle_seasons {
            let p = profile.pressure;
            let name = profile.season.id();
            if !(1..=4).contains(&p.minimum_reply)
                || !(0..=20).contains(&p.opening_guard)
                || p.cold_every > 100
                || !(0..=5).contains(&p.deadline)
                || !(0..=3).contains(&p.viva_growth)
                || !(0..=50).contains(&profile.resolve_bonus)
                || !(0..=100).contains(&profile.minimum_resolve)
            {
                errs.push(format!(
                    "battle_seasons.json: invalid {name} combat settings"
                ));
            }
            for (course, id) in &profile.draft {
                if !crate::game::DeckStyle::ALL
                    .iter()
                    .any(|s| s.course() == course)
                    || !self.cards.contains_key(id)
                {
                    errs.push(format!(
                        "battle_seasons.json: invalid {name} draft for '{course}' with card '{id}'"
                    ));
                }
            }
        }
    }
}
