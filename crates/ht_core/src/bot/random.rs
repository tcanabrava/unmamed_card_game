//! The random bot: mostly random legal moves, heading for the exit once the
//! map objective is met. Good for smoke tests (it reaches odd corners).

use crate::data::{CardKind, StoreKind};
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
                rng.pick(&dests)
                    .expect("current node is always reachable")
                    .0
                    .clone()
            };
            game.travel(&target)
        }
        Phase::Node => {
            let opts = game.node_options();
            let exit = opts
                .iter()
                .position(|o| o.kind == NodeOptionKind::Exit && o.available);
            let available: Vec<usize> = (0..opts.len()).filter(|&i| opts[i].available).collect();
            let choice = exit
                .unwrap_or_else(|| *rng.pick(&available).expect("'Do nothing' is always there"));
            game.choose_option(choice)
        }
        Phase::Store => {
            let node = game.position.clone();
            if rng.chance(30) {
                game.store_leave()
            } else if game.store_at(&node) == Some(StoreKind::Bookshop) {
                let stock = game.store_stock(&node);
                match rng.pick(&stock) {
                    Some(id) if game.store_refusal(id).is_none() => {
                        let i = stock.iter().position(|card| card == id).unwrap_or(0);
                        game.store_buy(i)
                    }
                    _ => game.store_leave(),
                }
            } else {
                let id = rng.pick(&game.owned_cards()).expect("not empty").clone();
                if game.store_refusal(&id).is_some() {
                    game.store_leave()
                } else {
                    game.store_remove(&id)
                }
            }
        }
        Phase::Encounter(enc) => {
            if !enc.opening_locked && rng.chance(25) {
                game.encounter_roll()
            } else if rng.chance(5) {
                game.encounter_flee()
            } else if enc.cards_left == 0 || game.hand.len() <= enc.locked_slots() {
                game.encounter_pass()
            } else {
                game.encounter_play(
                    enc.locked_slots() + rng.below(game.hand.len() - enc.locked_slots()),
                    &[],
                )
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
