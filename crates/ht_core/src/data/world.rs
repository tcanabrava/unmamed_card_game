//! The world's rules content: seasons and what can be done at each kind of
//! node. The city graph itself (`Map`, `City`, `MapNode`...) is in `ht_map`.

use super::Effect;
use serde::{Deserialize, Serialize};

pub use ht_map::*;

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Periodic {
    pub every: u32,
    pub text: String,
    pub effects: Vec<Effect>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Season {
    pub id: String,
    pub name: String,
    pub text: String,
    #[serde(default)]
    pub bus_modifier: i32,
    #[serde(default = "one")]
    pub rent_multiplier: f32,
    #[serde(default = "one")]
    pub cost_multiplier: f32,
    #[serde(default)]
    pub periodic: Option<Periodic>,
}

fn one() -> f32 {
    1.0
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct NodeAction {
    pub label: String,
    #[serde(default)]
    pub text: Option<String>,
    /// Money paid up front (scaled by the season's `cost_multiplier`).
    #[serde(default)]
    pub cost: i32,
    #[serde(default)]
    pub effects: Vec<Effect>,
    /// If set, the action starts an encounter against this enemy.
    #[serde(default)]
    pub encounter: Option<String>,
    /// Extra effects if that encounter is won.
    #[serde(default)]
    pub on_win: Vec<Effect>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct NodeType {
    pub id: String,
    pub name: String,
    pub actions: Vec<NodeAction>,
}
