//! Seeded dice rolls, shuffling, and d20 checks for games.
//!
//! Keep a [`Rng`] in your game state and pass it to actions that consume
//! randomness. The same seed and operation sequence reproduce the same rolls.
//! For [`d20::succeeds`], pass the natural roll and the total after bonuses.
//! A natural 1 always fails and a natural 20 always succeeds.
//! [`d20::success_chance`] calculates the odds directly from the target and bonus.
//!
//! ```
//! use ht_dice::{Rng, d20};
//!
//! let mut rng = Rng::new(1867);
//! let roll = rng.die(20);
//! let passed = d20::succeeds(roll, roll as i32 + 2, 12);
//! println!("Rolled {roll}. Passed: {passed}");
//! ```

pub mod d20;
pub mod rng;

pub use rng::Rng;
