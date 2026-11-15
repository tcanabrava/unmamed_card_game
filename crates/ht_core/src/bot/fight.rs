//! Pick useful discourse cards, respecting the same D4 allowance as human players.
use crate::game::{ActionResult, Game, Phase};
use ht_battle::CardKind;
pub(crate) fn act(game: &mut Game) -> ActionResult {
    let Phase::Encounter(enc) = &game.phase else {
        return Err("not in a battle".into());
    };
    if !enc.rolled {
        return game.encounter_roll();
    }
    if enc.cards_left == 0 || game.hand.is_empty() {
        return game.encounter_pass();
    }
    let mut temporary = 0;
    let mut incoming = 0;
    for id in &enc.enemy_plan {
        let card = game.data.enemy_cards[id].battle;
        match card.kind {
            CardKind::WebSearch => temporary += card.power,
            CardKind::Attack => incoming += card.power + enc.enemy_state.power + temporary,
            _ => {}
        }
    }
    let attacks = game
        .hand
        .iter()
        .filter(|id| game.data.cards[*id].battle.kind == CardKind::Attack)
        .count();
    let best = game
        .hand
        .iter()
        .enumerate()
        .map(|(i, id)| {
            let c = game.data.cards[id].battle;
            let score = match c.kind {
                CardKind::Attack => {
                    (c.power + enc.player_state.power + enc.player_state.temporary
                        - enc.enemy_state.shield)
                        .max(0) as f32
                        + 0.5
                }
                CardKind::Defense => {
                    c.power.min((incoming - enc.player_state.shield).max(0)) as f32
                        * if enc.patience <= incoming { 2. } else { 0.8 }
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
