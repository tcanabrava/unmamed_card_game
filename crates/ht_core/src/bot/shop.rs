//! When the smart bot trades cards, and which.

use crate::data::{Card, Garment, Impression, StoreKind};
use crate::game::{ActionResult, Game, Phase};

/// How much a card helps in fights: roughly the percentage won with three more
/// copies in the starting deck, as measured by `battle_balance --cards`.
pub(super) fn strength(card: &Card) -> f32 {
    use ht_battle::{CardKind::*, Twist::*};
    let power = card.battle.power as f32;
    let base = match card.battle.kind {
        Defense => 34. + power * 11.,
        Attack => 34. + power * 9.,
        WebSearch => 18. + power * 11.,
        Expose => 58.,
        DoubleStrike => 60.,
        CashIn | PowerTrip => 49.,
    };
    base + match card.battle.twist {
        Recruit => 18.,
        Credit => 17.,
        File => 13.,
        Plagiarise => 8.,
        Recover => 6.,
        Rally => 4.,
        Appeal => 1.,
        Espresso => -7.,
        _ => 0.,
    }
}

pub(super) enum Deal {
    /// Index into the stock.
    Buy(usize),
    /// Card id.
    Remove(String),
}

/// The deal worth making at `node` now, with the next rent put aside.
pub(super) fn deal(game: &Game, node: &str) -> Option<Deal> {
    let kind = game.store_at(node)?;
    let stores = game.data.stores.as_ref()?;
    let (rent, debt) = game.rent_day(game.season(), game.student.money);
    let affordable =
        |id: &str| game.student.money - game.store_price(kind, id) >= rent + debt + 60;
    let cards = &game.data.cards;
    let owned = game.owned_cards();
    let average = owned.iter().map(|id| strength(&cards[id])).sum::<f32>() / owned.len() as f32;
    match kind {
        StoreKind::Bookshop => game
            .store_stock(node)
            .iter()
            .enumerate()
            .filter(|(_, id)| affordable(id))
            .map(|(i, id)| (i, strength(&cards[id])))
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .filter(|(_, best)| *best > average + 5.)
            .map(|(i, _)| Deal::Buy(i)),
        StoreKind::Recycling if owned.len() > stores.min_deck => {
            // With only blocks left, the bot can get stuck defending indefinitely.
            let attacks = |id: &str| cards[id].battle.kind.is_attack();
            let spare = owned.iter().filter(|id| attacks(id)).nth(1).is_some();
            owned
                .iter()
                .filter(|id| (spare || !attacks(id)) && affordable(id))
                .map(|id| (strength(&cards[id]), id))
                .min_by(|a, b| a.0.total_cmp(&b.0))
                .filter(|(worst, _)| *worst < average - 8.)
                .map(|(_, id)| Deal::Remove(id.clone()))
        }
        StoreKind::Recycling => None,
    }
}

/// How well a garment suits the people of this chapter; the boss counts most.
fn fit(game: &Game, garment: &Garment) -> i32 {
    let worth = |enemy: &str| match garment.impression(enemy) {
        Impression::Good => 1,
        Impression::None => 0,
        Impression::Bad => -1,
    };
    let chapter = &game.data.maps[game.map_index].id;
    let street = game.data.street.as_ref().map_or(0, |s| {
        let seasonal = s.seasonal.get(chapter).into_iter().flatten();
        s.places.values().flatten().chain(&s.anywhere).chain(seasonal).map(|e| worth(e)).sum()
    });
    let boss = game.data.boss(game.map_index).map_or(0, |b| 4 * worth(&b.enemy));
    // Classes and exams, where most credits come from.
    let class: i32 = game.data.node_types.get("university").map_or(0, |kind| {
        kind.actions.iter().filter_map(|a| a.encounter.as_deref()).map(worth).sum()
    });
    street + boss + class
}

/// The garment worth buying at `node` now, with the next rent put aside.
pub(super) fn outfit(game: &Game, node: &str) -> Option<usize> {
    let garments = &game.data.garments.as_ref()?.garments;
    let (rent, debt) = game.rent_day(game.season(), game.student.money);
    let now = game.garment().map_or(0, |g| fit(game, g));
    game.garments_at(node)
        .into_iter()
        .filter(|(_, price)| game.student.money - price >= rent + debt + 60)
        .map(|(i, _)| (fit(game, &garments[i]), i))
        .max()
        .filter(|(best, _)| *best >= now + 4)
        .map(|(_, i)| i)
}

/// The nearest store with a deal, if the detour is short. Clothes are
/// bought in passing: going there costs a round, more than they are worth.
pub(super) fn errand(game: &Game) -> Option<String> {
    let dist = game.map().distances(&game.position);
    game.map()
        .nodes
        .iter()
        .filter(|n| n.id != game.police)
        .filter_map(|n| Some((*dist.get(&n.id)?, n)))
        .filter(|(d, n)| *d <= 2 && deal(game, &n.id).is_some())
        .min_by_key(|(d, _)| *d)
        .map(|(_, n)| n.id.clone())
}

pub(super) fn act(game: &mut Game) -> ActionResult {
    debug_assert!(matches!(game.phase, Phase::Store));
    if game.deals_left() == 0 {
        return game.store_leave();
    }
    match deal(game, &game.position) {
        Some(Deal::Buy(i)) => game.store_buy(i),
        Some(Deal::Remove(id)) => game.store_remove(&id),
        None => game.store_leave(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::GameData;
    use std::sync::Arc;

    #[test]
    fn recycling_keeps_the_last_attack() {
        let data = GameData::load(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/data")).unwrap();
        let mut game = Game::new(Arc::new(data), 962);
        let stores = game.data.stores.as_ref().unwrap();
        let node = &stores.recycling[0];
        game.student.money = 5000;
        game.deck.draw = vec!["bureaucratic_form".into(); stores.min_deck];
        game.deck.discard.clear();
        game.hand = vec!["show_student_card".into(); 2];
        assert!(matches!(deal(&game, node), Some(Deal::Remove(id)) if id == "show_student_card"));
        game.hand.pop();
        assert!(deal(&game, node).is_none());
    }
}
