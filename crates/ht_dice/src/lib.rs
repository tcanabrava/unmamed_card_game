//! Deterministic randomness and d20 checks for games.
//!
//! Plain Rust, no Bevy and no game content: every random number in the rules
//! comes from here, so a seed replays the same run forever.
//!
//! - [`rng`]: the deterministic generator (`Rng`): dice, shuffles, picks.
//! - [`d20`]: the d20 check rule and its odds.

pub mod d20;
pub mod rng;

pub use rng::Rng;
