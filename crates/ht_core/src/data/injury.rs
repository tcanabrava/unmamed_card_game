//! What a lost battle leaves behind, and where it is treated (`injuries.json`).

use super::GameData;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Data sets without this file start every battle at full health.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Injuries {
    pub difficulties: BTreeMap<String, Wounds>,
    /// Healed by a night at home. A hospital heals everything.
    pub sleep: i32,
    pub price: i32,
    /// Node ids, on every map that has them.
    pub hospitals: Vec<String>,
}

#[derive(Debug, Clone, Copy, Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Wounds {
    /// Health missing from the next battles after losing one.
    pub per_loss: i32,
    /// Losses in a row never take more than this.
    pub most: i32,
}

impl GameData {
    /// How this difficulty hurts, or not at all.
    pub fn wounds(&self) -> Wounds {
        self.injuries
            .as_ref()
            .and_then(|i| i.difficulties.get(&self.difficulty).copied())
            .unwrap_or_default()
    }
}

impl Injuries {
    pub(super) fn validate(&self, data: &GameData, errs: &mut Vec<String>) {
        let mut err = |s: String| errs.push(format!("injuries.json: {s}"));
        if self.sleep < 0 || self.price < 0 {
            err("sleep and price cannot be negative".into());
        }
        for id in ["easy", "normal", "hard"] {
            match self.difficulties.get(id) {
                Some(w) if w.per_loss < 0 => err(format!("'{id}' has a negative per_loss")),
                Some(w) if !(0..data.config.battle_composure).contains(&w.most) => {
                    err(format!("'{id}' must leave some health to fight with"));
                }
                Some(_) => {}
                None => err(format!("'{id}' is missing")),
            }
        }
        for id in &self.hospitals {
            if data.maps.iter().all(|map| map.node(id).is_none()) {
                err(format!("no map has a node '{id}'"));
            }
        }
    }
}
