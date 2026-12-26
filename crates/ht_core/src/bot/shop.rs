//! When the smart bot trades cards, and which.

use crate::data::{Card, StoreKind};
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
        StoreKind::Recycling if owned.len() > stores.min_deck => owned
            .iter()
            .filter(|id| affordable(id))
            .map(|id| (strength(&cards[id]), id))
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .filter(|(worst, _)| *worst < average - 8.)
            .map(|(_, id)| Deal::Remove(id.clone())),
        StoreKind::Recycling => None,
    }
}

/// The nearest store with a deal, if the detour is short.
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
