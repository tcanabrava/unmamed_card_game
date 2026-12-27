//! Enemies who get in the way together (`pairs.json`).

use super::{BattleProfile, Effect, Enemy, GameData};
use ht_battle::Trick;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Data sets without this file only have enemies who work alone.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Pairs {
    pub pairs: Vec<Pair>,
    /// Attack power for whoever is left when the other one is beaten.
    pub anger: i32,
    /// Replaces what a single enemy on the street pays.
    pub win: Vec<Effect>,
    pub difficulties: BTreeMap<String, PairLevel>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Pair {
    /// The one with the plan, then the helper.
    pub enemies: [String; 2],
    /// What the helper does for the first one.
    pub trick: Trick,
    /// When set, only the first enemy can bring the second, from this chapter on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub backup_from: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct PairLevel {
    /// Health of each, in percent of what they have alone.
    pub resolve: i32,
    /// Chapter id → chance in percent that someone who has a partner brings
    /// them along. Chapters that are not listed have no pairs.
    pub chance: BTreeMap<String, u32>,
    /// Chance for pairs with a designated leader once backup is available.
    #[serde(default)]
    pub backup_chance: u32,
}

impl Pair {
    pub fn has(&self, enemy: &str) -> bool {
        self.enemies.iter().any(|id| id == enemy)
    }

    /// The name used by the practice arena.
    pub fn id(&self) -> String {
        self.enemies.join("+")
    }
}

impl GameData {
    fn pair_level(&self) -> Option<&PairLevel> {
        self.pairs.as_ref()?.difficulties.get(&self.difficulty)
    }

    /// Who `enemy` works with.
    pub fn pair_of(&self, enemy: &str) -> Option<&Pair> {
        self.pairs.as_ref()?.pairs.iter().find(|p| p.has(enemy))
    }

    pub fn pair_chance(&self, chapter: &str) -> u32 {
        self.pair_level()
            .and_then(|level| level.chance.get(chapter).copied())
            .unwrap_or(0)
    }

    pub(crate) fn backup_chance(&self) -> u32 {
        self.pair_level().map_or(0, |level| level.backup_chance)
    }

    /// Each has less health than alone.
    pub fn pair_resolve(&self, profile: &BattleProfile, enemy: &Enemy) -> i32 {
        let percent = self.pair_level().map_or(100, |level| level.resolve);
        (profile.resolve(enemy) * percent + 50) / 100
    }
}

impl Pairs {
    pub(super) fn validate(&self, data: &GameData, errs: &mut Vec<String>) {
        let mut err = |s: String| errs.push(format!("pairs.json: {s}"));
        let mut seen = Vec::new();
        for pair in &self.pairs {
            for enemy in &pair.enemies {
                if !data.enemies.contains_key(enemy) {
                    err(format!("unknown enemy '{enemy}'"));
                }
                if seen.contains(&enemy) {
                    err(format!("'{enemy}' can only work with one other"));
                }
                seen.push(enemy);
            }
            if pair.trick == Trick::None {
                err(format!("'{}' needs a trick", pair.id()));
            }
            if let Some(first) = &pair.backup_from
                && data.maps.iter().all(|map| map.id != *first)
            {
                err(format!("unknown backup chapter '{first}'"));
            }
        }
        if !(1..=5).contains(&self.anger) {
            err("anger goes from 1 to 5".into());
        }
        for id in ["easy", "normal", "hard"] {
            let Some(level) = self.difficulties.get(id) else {
                err(format!("'{id}' is missing"));
                continue;
            };
            if !(10..=100).contains(&level.resolve) {
                err(format!("'{id}' needs 10 to 100 percent health"));
            }
            if level.backup_chance > 100 {
                err(format!("'{id}' needs a backup chance from 0 to 100"));
            }
            for (chapter, chance) in &level.chance {
                if data.maps.iter().all(|map| map.id != *chapter) {
                    err(format!("unknown chapter '{chapter}'"));
                }
                if *chance > 100 {
                    err(format!("'{chapter}' needs a chance from 0 to 100"));
                }
            }
        }
    }
}
