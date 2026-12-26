//! World utility and combat definitions. `battle` is the symmetric four-kind
//! discourse rule; legacy kind/outcomes describe utility outside combat.

use super::{Effect, Rarity};
use super::{Memory, Outcome};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CardKind {
    /// No world utility. Combat uses `battle`, independently of this classification.
    Action,
    /// Always gives `good`. No roll.
    Help,
    /// No outcome; changes a roll (`roll_bonus`) and/or the bus (`bus_bonus`).
    Modifier,
}

impl Default for CardKind {
    fn default() -> Self {
        Self::Action
    }
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Card {
    pub id: String,
    #[serde(default)]
    pub kind: CardKind,
    pub name: String,
    pub text: String,
    #[serde(default, skip_serializing_if = "Rarity::is_common")]
    pub rarity: Rarity,
    #[serde(default)]
    pub battle: ht_battle::Card,
    #[serde(default)]
    pub difficulty: i32,
    /// Legacy content metadata, ignored by discourse combat.
    #[serde(default)]
    pub counters: Vec<String>,
    #[serde(default)]
    pub good: Option<Outcome>,
    #[serde(default)]
    pub bad: Option<Outcome>,
    #[serde(default)]
    pub roll_bonus: i32,
    #[serde(default)]
    pub bus_bonus: i32,
}

/// An enemy's move ("intent"). Its effects hit the student unless blocked.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct EnemyCard {
    pub id: String,
    pub name: String,
    pub text: String,
    #[serde(default)]
    pub battle: ht_battle::Card,
    #[serde(default)]
    pub effects: Vec<Effect>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Enemy {
    #[serde(default)]
    pub passive: ht_battle::Passive,
    pub id: String,
    pub name: String,
    pub text: String,
    pub resolve: i32,
    pub patience: i32,
    pub deck: Vec<String>,
    #[serde(default)]
    pub win: Vec<Effect>,
    #[serde(default)]
    pub lose: Vec<Effect>,
    /// Student cards; one is given at random after a win.
    #[serde(default)]
    pub rewards: Vec<String>,
    #[serde(default)]
    pub memory: Option<Memory>,
}

#[derive(Debug, Clone, Copy, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SystemKind {
    /// Played on the System's turn.
    Event,
    /// Held in the System's hand and used to spoil the student's rolls.
    Modifier,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SystemCard {
    pub id: String,
    pub kind: SystemKind,
    pub name: String,
    pub text: String,
    #[serde(default)]
    pub effects: Vec<Effect>,
    /// For modifiers: added to the student's roll (so it should be negative).
    #[serde(default)]
    pub amount: i32,
    /// Season ids this event can happen in. Empty = any season.
    #[serde(default)]
    pub seasons: Vec<String>,
}

impl SystemCard {
    pub fn in_season(&self, season: &str) -> bool {
        self.seasons.is_empty() || self.seasons.iter().any(|s| s == season)
    }
}

/// A rule the Politician puts on a node for a few rounds.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Law {
    pub id: String,
    pub name: String,
    pub text: String,
    /// Applied every time the student arrives at the node.
    #[serde(default)]
    pub on_enter: Vec<Effect>,
    /// If true, the node's actions can't be used while the law is active.
    #[serde(default)]
    pub blocks: bool,
}
