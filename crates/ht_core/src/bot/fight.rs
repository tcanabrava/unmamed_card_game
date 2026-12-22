//! Pick useful discourse cards, respecting the same action budget as human players.
use crate::game::{ActionResult, Game, Phase};
use ht_battle::CardKind;
pub(crate) fn act(game: &mut Game) -> ActionResult {
    let Phase::Encounter(enc) = &game.phase else {
        return Err("not in a battle".into());
    };
    if enc.cards_left == 0 || game.hand.is_empty() {
        return game.encounter_pass();
    }
    let incoming = enc.incoming_damage(
        enc.enemy_plan
            .iter()
            .map(|id| game.data.enemy_cards[id].battle),
    );
    let attacks = game
        .hand
        .iter()
        .filter(|id| game.data.cards[*id].battle.kind.is_attack())
        .count();
    let best = game
        .hand
        .iter()
        .enumerate()
        .skip(enc.locked_slots())
        .map(|(i, id)| {
            let c = game.data.cards[id].battle;
            let score = match c.kind {
                CardKind::CashIn | CardKind::DoubleStrike | CardKind::Attack => {
                    (enc.player_state.attack(c) - enc.enemy_state.shield).max(0) as f32 + 0.5
                }
                CardKind::Expose => {
                    c.power.min(incoming) as f32
                        + if attacks > 0 && enc.cards_left > 1 {
                            2.
                        } else {
                            0.
                        }
                }
                CardKind::Defense => {
                    c.guard().min(incoming) as f32 * if enc.patience <= incoming { 2. } else { 0.8 }
                }
                CardKind::PowerTrip => {
                    if enc.round < 4 && enc.resolve > 4 {
                        c.power as f32 * 2.2
                    } else {
                        0.
                    }
                }
                CardKind::WebSearch => {
                    if enc.cards_left > 1 && attacks > 0 {
                        c.power as f32 * attacks.min(enc.cards_left as usize - 1) as f32 + 0.6
                    } else {
                        0.
                    }
                }
            };
            (i, score)
        })
        .max_by(|a, b| a.1.total_cmp(&b.1));
    if let Some((i, _)) = best.filter(|(_, score)| *score > 0.) {
        game.encounter_play(i, &[])
    } else {
        game.encounter_pass()
    }
}
