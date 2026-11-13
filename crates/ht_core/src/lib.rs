//! Hostile Takeover — the rules.
//!
//! Plain Rust, no Bevy: front-ends (`ht_gui`, `ht_text`) drive the `Game`
//! state machine, and the tests and bot simulations run it headless.
//!
//! - [`data`]: everything loaded from `assets/data/*.json`, plus validation.
//! - [`game`]: the state machine (`Game`, `Phase`) and its rules.
//! - [`bot`]: a simple automatic player for tests and simulations.
//! - [`rng`]: the deterministic RNG, re-exported from `ht_dice`.
//! - [`assets`]: finding the `assets/` folder at run time.
//! - [`cli`]: command-line options shared by the binaries.

pub mod assets;
pub mod bot;
pub mod cli;
pub mod data;
pub mod game;
/// The deterministic RNG lives in `ht_dice`; this keeps `ht_core::rng::Rng` working.
pub mod rng {
    pub use ht_dice::Rng;
}

pub use data::GameData;
pub use game::{Game, Phase};

pub mod message;
