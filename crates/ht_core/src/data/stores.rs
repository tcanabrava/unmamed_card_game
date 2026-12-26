//! Stores (`stores.json`): where cards are sold or thrown away, and at what price.

use super::GameData;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StoreKind {
    /// Sells cards.
    Bookshop,
    /// Takes a card out of the deck for good.
    Recycling,
}

/// Data sets without this file have no stores, and unpaid bills are forgotten.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Stores {
    /// Node ids, on every map that has them.
    pub bookshops: Vec<String>,
    pub recycling: Vec<String>,
    /// The bookshops change their stock every so many rounds.
    pub restock_rounds: u32,
    /// Deals per round. Trading does not take the turn.
    pub deals: u32,
    pub buy_price: i32,
    pub remove_price: i32,
    /// Added to `remove_price` for every card removed in this run.
    pub remove_step: i32,
    /// Smallest deck a card may be removed from, hand included.
    pub min_deck: usize,
    /// Most that is collected from the student's debt on every rent day.
    pub debt_instalment: i32,
}

impl Stores {
    pub fn at(&self, node: &str) -> Option<StoreKind> {
        if self.bookshops.iter().any(|id| id == node) {
            Some(StoreKind::Bookshop)
        } else if self.recycling.iter().any(|id| id == node) {
            Some(StoreKind::Recycling)
        } else {
            None
        }
    }

    pub(super) fn validate(&self, data: &GameData, errs: &mut Vec<String>) {
        let mut err = |s: String| errs.push(format!("stores.json: {s}"));
        if self.restock_rounds == 0 || self.deals == 0 || self.debt_instalment <= 0 {
            err("restock_rounds, deals and debt_instalment must be positive".into());
        }
        if self.buy_price < 0 || self.remove_price < 0 || self.remove_step < 0 {
            err("prices cannot be negative".into());
        }
        if self.min_deck == 0 {
            err("min_deck must be at least 1".into());
        }
        let ids: Vec<_> = self.bookshops.iter().chain(&self.recycling).collect();
        for (i, id) in ids.iter().enumerate() {
            if ids[..i].contains(id) {
                err(format!("'{id}' is listed twice"));
            }
            if data.maps.iter().all(|map| map.node(id).is_none()) {
                err(format!("no map has a place '{id}'"));
            }
        }
    }
}
