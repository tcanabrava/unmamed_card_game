//! Who gets in the student's way on arrival, and how often (`street.json`).

use super::{Effect, GameData};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Data sets without this file only have the enemies standing on the map.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Street {
    /// Chapter id → chance in percent after 0, 1, 2... quiet arrivals. The last
    /// one keeps counting; a chapter that is not listed stays quiet.
    pub odds: BTreeMap<String, Vec<u32>>,
    /// What beating them brings, instead of the enemy's own prize and card.
    pub win: Vec<Effect>,
    /// Percent of selections that become fights. A miss leaves the stop quiet.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub appearance: BTreeMap<String, u32>,
    /// Node type → enemies found there.
    pub places: BTreeMap<String, Vec<String>>,
    /// Extra opponents at a named stop, in addition to its usual crowd.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub locals: BTreeMap<String, Vec<String>>,
    /// Everywhere else.
    pub anywhere: Vec<String>,
    /// Season id → enemies who join in everywhere.
    #[serde(default)]
    pub seasonal: BTreeMap<String, Vec<String>>,
}

impl Street {
    pub fn chance(&self, chapter: &str, quiet: u32) -> u32 {
        self.odds.get(chapter).map_or(0, |odds| {
            let last = odds.len().saturating_sub(1);
            odds.get(last.min(quiet as usize)).copied().unwrap_or(0)
        })
    }

    pub fn enemies(&self, node: &str, kind: &str, season: &str) -> Vec<&String> {
        self.places
            .get(kind)
            .unwrap_or(&self.anywhere)
            .iter()
            .chain(self.locals.get(node).into_iter().flatten())
            .chain(self.seasonal.get(season).into_iter().flatten())
            .collect()
    }

    pub(super) fn validate(&self, data: &GameData, errs: &mut Vec<String>) {
        let mut err = |s: String| errs.push(format!("street.json: {s}"));
        for (chapter, odds) in &self.odds {
            if data.maps.iter().all(|map| map.id != *chapter) {
                err(format!("unknown chapter '{chapter}'"));
            }
            if odds.is_empty() || odds.iter().any(|chance| *chance > 100) {
                err(format!("'{chapter}' needs chances from 0 to 100"));
            }
        }
        for (enemy, chance) in &self.appearance {
            if !data.enemies.contains_key(enemy) {
                err(format!("unknown enemy '{enemy}'"));
            }
            if *chance > 100 {
                err(format!("'{enemy}' needs an appearance chance from 0 to 100"));
            }
        }
        for kind in self.places.keys() {
            if !data.node_types.contains_key(kind) {
                err(format!("unknown node type '{kind}'"));
            }
        }
        for node in self.locals.keys() {
            if !data.maps.iter().any(|map| map.node(node).is_some()) {
                err(format!("unknown location '{node}'"));
            }
        }
        for season in self.seasonal.keys() {
            if data.seasons.iter().all(|s| s.id != *season) {
                err(format!("unknown season '{season}'"));
            }
        }
        if self.anywhere.is_empty() || self.places.values().any(Vec::is_empty) {
            err("every list of enemies needs someone in it".into());
        }
        let lists = self.places.values().chain(self.locals.values()).chain(self.seasonal.values());
        for enemy in lists.flatten().chain(&self.anywhere) {
            if !data.enemies.contains_key(enemy) {
                err(format!("unknown enemy '{enemy}'"));
            }
        }
    }
}
