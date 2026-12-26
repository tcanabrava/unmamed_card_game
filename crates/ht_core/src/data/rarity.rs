//! How official a card is: a photocopy, stamped, or notarised (`rarities.json`).

use super::{Card, GameData};
use crate::rng::Rng;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Rarity {
    #[default]
    Common,
    Uncommon,
    Rare,
}

impl Rarity {
    pub const ALL: [Self; 3] = [Self::Common, Self::Uncommon, Self::Rare];

    /// Fluent id of its name.
    pub fn label(self) -> &'static str {
        match self {
            Self::Common => "rarity-common",
            Self::Uncommon => "rarity-uncommon",
            Self::Rare => "rarity-rare",
        }
    }

    pub(super) fn is_common(&self) -> bool {
        *self == Self::Common
    }
}

#[derive(Debug, Clone, Copy, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct RarityRule {
    /// Odds of a slot in a reward or a stock, relative to the other rarities.
    pub weight: u32,
    /// What a bookshop asks.
    pub price: i32,
}

/// Data sets without this file offer every card equally often at `buy_price`.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Rarities {
    pub common: RarityRule,
    pub uncommon: RarityRule,
    pub rare: RarityRule,
}

impl Rarities {
    pub fn rule(&self, rarity: Rarity) -> RarityRule {
        match rarity {
            Rarity::Common => self.common,
            Rarity::Uncommon => self.uncommon,
            Rarity::Rare => self.rare,
        }
    }

    pub(super) fn validate(&self, data: &GameData, errs: &mut Vec<String>) {
        let mut err = |s: String| errs.push(format!("rarities.json: {s}"));
        if Rarity::ALL.iter().any(|r| self.rule(*r).price < 0) {
            err("prices cannot be negative".into());
        }
        if Rarity::ALL.iter().all(|r| self.rule(*r).weight == 0) {
            err("one weight must be positive".into());
        }
        // Two cards that do the same thing cannot be worth different money.
        let cards: Vec<&Card> = data.cards.values().collect();
        for (i, a) in cards.iter().enumerate() {
            for b in &cards[i + 1..] {
                if a.battle == b.battle && a.rarity != b.rarity {
                    err(format!(
                        "'{}' and '{}' fight alike but differ in rarity",
                        a.id, b.id
                    ));
                }
            }
        }
    }
}

impl GameData {
    /// Moves `slots` cards to the front of a shuffled pool by rarity odds.
    pub(crate) fn deal_by_rarity(&self, rng: &mut Rng, pool: &mut Vec<String>, slots: usize) {
        let Some(rarities) = &self.rarities else {
            return;
        };
        for slot in 0..slots.min(pool.len()) {
            let left = |rarity: Rarity| {
                pool[slot..]
                    .iter()
                    .position(|id| self.cards[id].rarity == rarity)
            };
            let odds: Vec<(usize, u32)> = Rarity::ALL
                .into_iter()
                .filter_map(|r| Some((slot + left(r)?, rarities.rule(r).weight)))
                .collect();
            let total: u32 = odds.iter().map(|(_, weight)| weight).sum();
            if total == 0 {
                return;
            }
            let mut roll = rng.below(total as usize) as u32;
            let Some((at, _)) = odds.into_iter().find(|(_, weight)| {
                let hit = roll < *weight;
                roll = roll.saturating_sub(*weight);
                hit
            }) else {
                return;
            };
            let card = pool.remove(at);
            pool.insert(slot, card);
        }
    }
}
