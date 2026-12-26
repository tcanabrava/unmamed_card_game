//! What people think of the student's clothes (`garments.json`).

use super::GameData;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Data sets without this file have clothes only for show.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Garments {
    /// How much a first impression is worth on each difficulty.
    pub difficulties: BTreeMap<String, Shields>,
    /// Node ids where clothes are sold, on every map that has them.
    pub shops: Vec<String>,
    pub garments: Vec<Garment>,
}

/// Shield at the start of the fight, for one round.
#[derive(Debug, Clone, Copy, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Shields {
    /// For the student, after a good impression.
    pub good: i32,
    /// For the enemy, after a bad one.
    pub bad: i32,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Garment {
    /// Also the name of its pictures.
    pub id: String,
    pub name: String,
    pub price: i32,
    /// Enemies who take the student more seriously in this.
    pub helps: Vec<String>,
    /// Enemies who take the student less seriously in this.
    pub hurts: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Impression {
    Good,
    None,
    Bad,
}

impl Garment {
    pub fn impression(&self, enemy: &str) -> Impression {
        let on = |list: &[String]| list.iter().any(|id| id == enemy);
        if on(&self.helps) {
            Impression::Good
        } else if on(&self.hurts) {
            Impression::Bad
        } else {
            Impression::None
        }
    }
}

impl Garments {
    pub fn get(&self, id: &str) -> Option<&Garment> {
        self.garments.iter().find(|g| g.id == id)
    }

    pub(super) fn validate(&self, data: &GameData, errs: &mut Vec<String>) {
        let mut err = |s: String| errs.push(format!("garments.json: {s}"));
        for id in ["easy", "normal", "hard"] {
            match self.difficulties.get(id) {
                Some(s) if [s.good, s.bad].iter().all(|n| (0..=10).contains(n)) => {}
                Some(_) => err(format!("'{id}' needs shields from 0 to 10")),
                None => err(format!("'{id}' is missing")),
            }
        }
        for (i, garment) in self.garments.iter().enumerate() {
            let id = &garment.id;
            if self.garments[..i].iter().any(|g| g.id == *id) {
                err(format!("'{id}' is listed twice"));
            }
            if garment.price < 0 {
                err(format!("'{id}' has a negative price"));
            }
            for enemy in garment.helps.iter().chain(&garment.hurts) {
                if !data.enemies.contains_key(enemy) {
                    err(format!("'{id}': unknown enemy '{enemy}'"));
                }
                if garment.helps.contains(enemy) && garment.hurts.contains(enemy) {
                    err(format!("'{id}' both helps and hurts with '{enemy}'"));
                }
            }
        }
        for id in &self.shops {
            if data.maps.iter().all(|map| map.node(id).is_none()) {
                err(format!("no map has a node '{id}'"));
            }
        }
    }
}
