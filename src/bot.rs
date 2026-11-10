//! A simple automatic player, used for smoke tests and (later) balance
//! simulations. It is not smart: it plays mostly at random, but heads for the
//! exit once the map objective is met.

use crate::data::CardKind;
use crate::game::{Game, NodeOptionKind, Phase};
use crate::rng::Rng;

/// Makes one decision. Returns false if the game is over.
pub fn step(game: &mut Game, rng: &mut Rng) -> bool {
    let data = game.data.clone();
    let result = match &game.phase {
        Phase::GameOver { .. } => return false,
        Phase::Bus => {
            let playable: Vec<usize> = (0..game.hand.len())
                .filter(|&i| {
                    let c = &data.cards[&game.hand[i]];
                    c.kind == CardKind::Help || c.bus_bonus != 0
                })
                .collect();
            match rng.pick(&playable) {
                Some(&i) if rng.chance(25) => game.play_card(i),
                _ => game.roll_bus(),
            }
        }
        Phase::Move { .. } => {
            let dests = game.destinations();
            let exit = game.map().exit.clone();
            let target = if game.objective_met() && dests.iter().any(|(n, _)| *n == exit) {
                exit
            } else {
                rng.pick(&dests).expect("current node is always reachable").0.clone()
            };
            game.travel(&target)
        }
        Phase::Node => {
            let opts = game.node_options();
            let exit = opts.iter().position(|o| o.kind == NodeOptionKind::Exit && o.available);
            let available: Vec<usize> = (0..opts.len()).filter(|&i| opts[i].available).collect();
            let choice = exit.unwrap_or_else(|| *rng.pick(&available).expect("'Do nothing' is always there"));
            game.choose_option(choice)
        }
        Phase::Encounter(_) => {
            let main: Vec<usize> = (0..game.hand.len())
                .filter(|&i| data.cards[&game.hand[i]].kind != CardKind::Modifier)
                .collect();
            let mods: Vec<usize> = (0..game.hand.len())
                .filter(|&i| data.cards[&game.hand[i]].roll_bonus != 0)
                .take(data.config.max_modifiers)
                .collect();
            if rng.chance(5) {
                game.encounter_flee()
            } else if let Some(&card) = rng.pick(&main) {
                let is_help = data.cards[&game.hand[card]].kind == CardKind::Help;
                game.encounter_play(card, if is_help { &[] } else { &mods })
            } else {
                game.encounter_pass()
            }
        }
        Phase::Draft { choices } => {
            let i = rng.below(choices.len());
            game.choose_draft(i)
        }
        Phase::FinalExam(exam) => {
            let i = rng.below(exam.options.len());
            game.exam_answer(i)
        }
    };
    if let Err(e) = result {
        panic!("bot made an illegal move in {:?}: {e}", game.phase);
    }
    true
}
