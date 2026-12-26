//! Who guards the way out of each chapter (`bosses.json`).

use super::{Effect, GameData};
use ht_battle::{Passive, SecondWind};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Data sets without this file have open exits.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Bosses {
    /// Chapter id → its boss.
    pub chapters: BTreeMap<String, Boss>,
    pub difficulties: BTreeMap<String, BossLevel>,
}

/// An ordinary enemy, on the day that matters.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Boss {
    pub enemy: String,
    /// Replaces the enemy's health and the chapter's bonus.
    pub resolve: i32,
    pub second: SecondPhase,
    /// Replaces the enemy's prize. Every boss also leaves a notarised card.
    pub win: Vec<Effect>,
}

/// What changes at half health.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SecondPhase {
    pub passive: Passive,
    #[serde(default)]
    pub heal: i32,
    /// Drawn from the round after the change. A visible plan is never altered.
    pub deck: Vec<String>,
}

#[derive(Debug, Clone, Copy, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct BossLevel {
    /// Added to every boss's health.
    pub resolve: i32,
    pub second_phase: bool,
}

impl GameData {
    fn boss_level(&self) -> Option<BossLevel> {
        let bosses = self.bosses.as_ref()?;
        bosses.difficulties.get(&self.difficulty).copied()
    }

    pub fn boss(&self, chapter: usize) -> Option<&Boss> {
        let map = self.maps.get(chapter)?;
        self.bosses.as_ref()?.chapters.get(&map.id)
    }

    pub fn boss_resolve(&self, boss: &Boss) -> i32 {
        boss.resolve + self.boss_level().map_or(0, |level| level.resolve)
    }

    /// The second phase, if this difficulty has one.
    pub fn second_phase<'a>(&self, boss: &'a Boss) -> Option<&'a SecondPhase> {
        self.boss_level()
            .is_some_and(|level| level.second_phase)
            .then_some(&boss.second)
    }
}

impl SecondPhase {
    pub fn wind(&self) -> SecondWind {
        SecondWind {
            passive: self.passive,
            heal: self.heal,
        }
    }
}

impl Bosses {
    pub(super) fn validate(&self, data: &GameData, errs: &mut Vec<String>) {
        let mut err = |s: String| errs.push(format!("bosses.json: {s}"));
        for (chapter, boss) in &self.chapters {
            if data.maps.iter().all(|map| map.id != *chapter) {
                err(format!("unknown chapter '{chapter}'"));
            }
            if !data.enemies.contains_key(&boss.enemy) {
                err(format!("unknown enemy '{}'", boss.enemy));
            }
            if boss.second.passive == Passive::None || boss.second.heal < 0 {
                err(format!("'{chapter}' needs a rule and no negative healing"));
            }
            if boss.second.deck.is_empty() {
                err(format!("'{chapter}' has no second deck"));
            }
            for id in &boss.second.deck {
                if !data.enemy_cards.contains_key(id) {
                    err(format!("unknown enemy card '{id}'"));
                }
            }
            for level in self.difficulties.values() {
                if !(2..=100).contains(&(boss.resolve + level.resolve)) {
                    err(format!("'{chapter}' needs 2 to 100 health"));
                }
            }
        }
        if ["easy", "normal", "hard"]
            .iter()
            .any(|id| !self.difficulties.contains_key(*id))
        {
            err("needs easy, normal and hard".into());
        }
    }
}
