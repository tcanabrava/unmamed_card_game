//! Automatic players, for tests, `--auto`, `--bot-steps` and balancing.
//!
//! - [`step`]: the random bot (smoke tests: it reaches odd corners).
//! - [`smart_step`]: a goal-directed bot that plays like a sensible human:
//!   it walks to what it needs, scores node options against its needs and
//!   rehearses the visible reply in fights. Use it to judge balance.
//! - [`play_out`]: plays a whole game with either bot.

pub mod fight;
mod needs;
mod random;
mod shop;
mod smart;

pub use random::step;
pub use smart::smart_step;

use crate::data::EndingCause;
use crate::game::{Game, Phase};
use crate::rng::Rng;

/// Which bot plays.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Bot {
    Random,
    Smart,
}

/// Plays until the game ends (or `max_steps`). Returns the ending, if any.
pub fn play_out(game: &mut Game, rng: &mut Rng, bot: Bot, max_steps: usize) -> Option<EndingCause> {
    for _ in 0..max_steps {
        let more = match bot {
            Bot::Random => step(game, rng),
            Bot::Smart => smart_step(game, rng),
        };
        if !more {
            break;
        }
    }
    match &game.phase {
        Phase::GameOver { cause, .. } => Some(*cause),
        _ => None,
    }
}
