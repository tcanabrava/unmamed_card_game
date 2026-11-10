//! Choosing what to play in an encounter.

use crate::data::CardKind;
use crate::game::{ActionResult, Game, Phase};

/// Chance that d20 + `bonus` reaches `difficulty` (natural 1 fails, 20 wins).
pub(crate) fn success_chance(difficulty: i32, bonus: i32) -> f32 {
    let need = (difficulty - bonus).clamp(2, 20);
    (21 - need) as f32 / 20.0
}

/// Plays the card with the best expected damage to the enemy's resolve,
/// adding roll modifiers when the odds are poor. Passes with no cards.
pub(crate) fn act(game: &mut Game) -> ActionResult {
    let Phase::Encounter(enc) = &game.phase else { return Err("not in an encounter".into()) };
    let data = game.data.clone();
    let cfg = &data.config;

    let mut mods: Vec<(usize, i32)> = (0..game.hand.len())
        .filter_map(|i| {
            let c = &data.cards[&game.hand[i]];
            (c.kind == CardKind::Modifier && c.roll_bonus != 0).then_some((i, c.roll_bonus))
        })
        .collect();
    mods.sort_by_key(|m| -m.1);

    let damage = |effects: &[crate::data::Effect]| -> f32 {
        effects
            .iter()
            .map(|e| match e {
                crate::data::Effect::Resolve { amount } => -*amount as f32,
                _ => 0.0,
            })
            .sum()
    };

    let mut best: Option<(f32, usize, bool)> = None; // (score, card, use modifiers)
    for (i, id) in game.hand.iter().enumerate() {
        let c = &data.cards[id];
        let good = c.good.as_ref().map(|o| damage(&o.effects)).unwrap_or(0.0);
        let (score, with_mods) = match c.kind {
            CardKind::Help => (good + 0.3, false),
            CardKind::Action => {
                let counter = if c.counters.contains(&enc.intent) { cfg.counter_bonus } else { 0 };
                let plain = success_chance(c.difficulty, counter);
                let bonus: i32 = mods.iter().take(cfg.max_modifiers).map(|m| m.1).sum();
                let boosted = success_chance(c.difficulty, counter + bonus);
                // Spend modifiers only when they really change the odds.
                let use_mods = bonus > 0 && plain < 0.7 && boosted - plain > 0.15;
                let p = if use_mods { boosted } else { plain };
                // Success also blocks the intent: worth a bit on its own.
                (p * (good + 0.6) - if use_mods { 0.25 } else { 0.0 }, use_mods)
            }
            CardKind::Modifier => continue,
        };
        if best.is_none_or(|b| score > b.0) {
            best = Some((score, i, with_mods));
        }
    }
    match best {
        Some((_, card, with_mods)) => {
            let chosen: Vec<usize> =
                if with_mods { mods.iter().take(cfg.max_modifiers).map(|m| m.0).collect() } else { Vec::new() };
            game.encounter_play(card, &chosen)
        }
        None => game.encounter_pass(),
    }
}

#[cfg(test)]
mod tests {
    use super::success_chance;

    #[test]
    fn odds() {
        assert_eq!(success_chance(11, 0), 0.5);
        assert_eq!(success_chance(30, 0), 0.05); // only a natural 20
        assert_eq!(success_chance(1, 0), 0.95); // a natural 1 still fails
    }
}
