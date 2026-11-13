//! Hostile Takeover — the dice.
//!
//! Plain Rust, no Bevy and no game content: every random number in the rules
//! comes from here, so a seed replays the same run forever.
//!
//! - [`rng`]: the deterministic generator (`Rng`): dice, shuffles, picks.

pub mod rng;

pub use rng::Rng;
