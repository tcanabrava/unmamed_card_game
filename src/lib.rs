//! Hostile Takeover — rules core.
//!
//! Everything in this crate except the (future) Bevy front-end is plain Rust:
//! no Bevy types, so the rules can be unit-tested and simulated headless.

pub mod bot;
pub mod data;
pub mod game;
pub mod rng;

pub use data::GameData;
pub use game::{Game, Phase};
