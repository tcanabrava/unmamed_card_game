//! Shuffled draw and discard piles for any card type.
//!
//! Supply card IDs or card values to [`Pile::new`]. Pass your game's RNG when
//! drawing so the discard pile can be shuffled back in if the draw pile runs
//! out. [`Pile::draw`] returns `None` when both piles are empty.
//! The host owns hands and decides when each card goes to the discard pile.
//!
//! ```
//! use ht_cards::Pile;
//! use ht_dice::Rng;
//!
//! let mut rng = Rng::new(1867);
//! let mut deck = Pile::new(vec!["prepare", "negotiate"], &mut rng);
//! if let Some(card) = deck.draw(&mut rng) {
//!     // Resolve this card before discarding it.
//!     deck.discard.push(card);
//! }
//! ```
use ht_dice::Rng;
use serde::{Deserialize, Serialize};

/// A draw pile with a discard pile that is reshuffled in when it runs out.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Pile<T = String> {
    pub draw: Vec<T>,
    pub discard: Vec<T>,
}

impl<T> Default for Pile<T> {
    fn default() -> Self {
        Self {
            draw: Vec::new(),
            discard: Vec::new(),
        }
    }
}

impl<T> Pile<T> {
    pub fn new(mut cards: Vec<T>, rng: &mut Rng) -> Self {
        rng.shuffle(&mut cards);
        Pile {
            draw: cards,
            discard: Vec::new(),
        }
    }

    pub fn draw(&mut self, rng: &mut Rng) -> Option<T> {
        if self.draw.is_empty() {
            std::mem::swap(&mut self.draw, &mut self.discard);
            rng.shuffle(&mut self.draw);
        }
        self.draw.pop()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_piles_return_none() {
        let mut pile = Pile::<u32>::new(vec![], &mut Rng::new(1));
        assert_eq!(pile.draw(&mut Rng::new(2)), None);
    }

    #[test]
    fn discards_are_recycled_only_after_the_draw_pile_is_exhausted() {
        let mut rng = Rng::new(7);
        let mut pile = Pile {
            draw: vec![10, 20],
            discard: vec![30, 40],
        };
        assert_eq!(pile.draw(&mut rng), Some(20));
        assert_eq!(pile.draw(&mut rng), Some(10));
        assert_eq!(pile.discard, [30, 40]);
        let mut recycled = vec![pile.draw(&mut rng).unwrap(), pile.draw(&mut rng).unwrap()];
        recycled.sort();
        assert_eq!(recycled, [30, 40]);
        assert!(pile.discard.is_empty());
        assert_eq!(pile.draw(&mut rng), None);
    }

    #[test]
    fn seeded_draws_and_recycling_are_reproducible() {
        let play = || {
            let mut rng = Rng::new(42);
            let mut pile = Pile::new((0..12).collect(), &mut rng);
            let mut draws = Vec::new();
            for _ in 0..30 {
                let card = pile.draw(&mut rng).unwrap();
                draws.push(card);
                pile.discard.push(card);
            }
            draws
        };
        assert_eq!(play(), play());
    }
}
