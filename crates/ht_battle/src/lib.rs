//! The battle system: one fight against an enemy that shows its next move.
//!
//! Plain Rust, no Bevy and no game content. Cards, enemies and what their
//! effects do belong to the host; this crate keeps the numbers of a fight:
//!
//! - [`Fight`]: the enemy's resolve (wear it down to win), its patience (the
//!   exchanges left before it wins) and the intent it will use next.
//! - [`attack`]: one d20 attack against a difficulty, which the opponent may
//!   spoil with a penalty from its hand.
//!
//! An exchange is: the player answers the shown intent (attack, help, pass),
//! the host applies the effects, then calls [`Fight::end_exchange`].

use ht_dice::{Rng, d20};
use serde::{Deserialize, Serialize};

/// How a fight stands after an exchange.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Standing {
    /// The enemy's resolve is gone.
    Won,
    /// The enemy ran out of patience first.
    Lost,
    /// The enemy shows its next intent.
    Continues,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Fight {
    pub enemy: String,
    pub resolve: i32,
    pub patience: i32,
    /// The enemy card that will hit unless it is blocked.
    pub intent: String,
    deck: Vec<String>,
    next: usize,
}

impl Fight {
    /// Shuffles the enemy's `deck` of intents and shows the first one.
    /// Panics if the deck is empty.
    pub fn start(
        enemy: impl Into<String>,
        resolve: i32,
        patience: i32,
        mut deck: Vec<String>,
        rng: &mut Rng,
    ) -> Self {
        assert!(!deck.is_empty(), "an enemy needs at least one intent");
        rng.shuffle(&mut deck);
        Fight {
            enemy: enemy.into(),
            resolve,
            patience,
            intent: deck[0].clone(),
            deck,
            next: 1,
        }
    }

    /// The enemy's intents in the order it cycles through them.
    pub fn deck(&self) -> &[String] {
        &self.deck
    }

    /// Ends an exchange: costs one patience, then either decides the fight
    /// or moves on to the next intent.
    pub fn end_exchange(&mut self) -> Standing {
        self.patience -= 1;
        if self.resolve <= 0 {
            Standing::Won
        } else if self.patience <= 0 {
            Standing::Lost
        } else {
            self.intent = self.deck[self.next % self.deck.len()].clone();
            self.next = (self.next + 1) % self.deck.len();
            Standing::Continues
        }
    }
}

/// The result of one d20 attack.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Attack {
    /// Roll plus bonuses, including the spoiler's penalty if one was used.
    pub total: i32,
    pub success: bool,
    /// Index into the spoilers of the one the opponent spent.
    pub spoiler: Option<usize>,
}

/// Resolves a d20 `roll` with `bonus` against `difficulty`.
///
/// `spoilers` are the penalties (negative amounts) the opponent holds. It
/// spends the smallest one that turns a success into a failure; a natural
/// 20 cannot be spoiled.
pub fn attack(roll: u32, bonus: i32, difficulty: i32, spoilers: &[i32]) -> Attack {
    let total = roll as i32 + bonus;
    let success = d20::succeeds(roll, total, difficulty);
    if success && roll != 20 {
        let best = spoilers
            .iter()
            .enumerate()
            .filter(|(_, amount)| total + **amount < difficulty)
            .max_by_key(|(_, amount)| **amount)
            .map(|(i, _)| i);
        if let Some(i) = best {
            return Attack {
                total: total + spoilers[i],
                success: false,
                spoiler: Some(i),
            };
        }
    }
    Attack {
        total,
        success,
        spoiler: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn deck() -> Vec<String> {
        ["threat", "fine", "paperwork"].map(String::from).to_vec()
    }

    #[test]
    fn intents_cycle_through_the_shuffled_deck() {
        let mut fight = Fight::start("clerk", 99, 99, deck(), &mut Rng::new(3));
        let order = fight.deck().to_vec();
        let mut sorted = order.clone();
        sorted.sort();
        assert_eq!(sorted, ["fine", "paperwork", "threat"]);
        for turn in 0..7 {
            assert_eq!(fight.intent, order[turn % 3]);
            assert_eq!(fight.end_exchange(), Standing::Continues);
        }
    }

    #[test]
    fn same_seed_same_fight() {
        let a = Fight::start("clerk", 5, 5, deck(), &mut Rng::new(11));
        let b = Fight::start("clerk", 5, 5, deck(), &mut Rng::new(11));
        assert_eq!(a.deck(), b.deck());
    }

    #[test]
    fn resolve_wins_before_patience_loses() {
        let mut fight = Fight::start("clerk", 2, 1, deck(), &mut Rng::new(1));
        fight.resolve = 0;
        assert_eq!(fight.end_exchange(), Standing::Won);

        let mut fight = Fight::start("clerk", 2, 2, deck(), &mut Rng::new(1));
        assert_eq!(fight.end_exchange(), Standing::Continues);
        assert_eq!(fight.end_exchange(), Standing::Lost);
    }

    #[test]
    fn attacks_follow_the_d20_rule() {
        assert!(attack(12, 0, 12, &[]).success);
        assert!(!attack(11, 0, 12, &[]).success);
        assert_eq!(attack(9, 3, 12, &[]).total, 12);
        assert!(attack(20, 0, 99, &[]).success);
        assert!(!attack(1, 99, 2, &[]).success);
    }

    #[test]
    fn the_smallest_sufficient_spoiler_is_spent() {
        // 14 against 12: -1 is not enough, -3 is, -5 would be wasteful.
        let spoiled = attack(14, 0, 12, &[-5, -1, -3]);
        assert_eq!(spoiled, Attack { total: 11, success: false, spoiler: Some(2) });
        // Nothing is spent on a failure, on a natural 20, or when nothing helps.
        assert_eq!(attack(5, 0, 12, &[-5]).spoiler, None);
        assert_eq!(attack(20, 0, 12, &[-50]).spoiler, None);
        assert_eq!(attack(19, 0, 12, &[-1, -2]).spoiler, None);
    }
}
