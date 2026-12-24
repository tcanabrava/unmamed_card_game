//! The terminal front-end for Hostile Takeover.
//!
//! Load [`ht_core::GameData`], wrap it in an `Arc`, and call [`run`] with
//! a seed. Set `auto` to `true` to let the bot play.
//!
//! From the workspace, run the terminal binary without the GUI feature:
//!
//! ```sh
//! cargo run --release --no-default-features --bin hostile_takeover_text
//! ```

mod play;
mod view;

use ht_core::data::EndingCause;
use ht_core::rng::Rng;
use ht_core::{Game, GameData, Phase, bot};
use std::sync::Arc;

/// Plays one game in the terminal. With `auto`, the bot plays instead.
pub fn run(data: Arc<GameData>, seed: u64, auto: bool, style: ht_core::game::DeckStyle) {
    println!("HOSTILE TAKEOVER — seed {seed}  (type 'help' at any prompt)\n");
    let mut game = match Game::new_with_deck(data, seed, None, style) {
        Ok(game) => game,
        Err(error) => {
            eprintln!("{error}");
            return;
        }
    };
    println!("{} · {}", style.name().english(), style.hint().english());
    if auto {
        let mut rng = Rng::new(seed ^ 0xB07);
        loop {
            view::print_log(&mut game);
            if !bot::step(&mut game, &mut rng) {
                break;
            }
        }
    } else {
        play::play(&mut game);
    }
    view::print_log(&mut game);
    if let Phase::GameOver { cause, text } = &game.phase {
        println!("\n████ {} ████", cause.title().to_uppercase());
        if *cause == EndingCause::Graduated {
            println!("After {} rounds, our student made it.", game.round);
        } else {
            println!("After {} rounds, our student gave it all up.", game.round);
        }
        println!("{text}");
        println!("\n(seed {})", game.seed);
    }
}
