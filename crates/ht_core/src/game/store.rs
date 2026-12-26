//! Buying cards and getting rid of them. Getting to a store is the effort:
//! trading there leaves the turn's action free, up to a few deals a round.

use super::*;
use crate::data::{Card, StoreKind};

/// A card that left a bookshop before its next delivery.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Sold {
    pub node: String,
    pub delivery: u32,
    pub card: String,
}

/// Cash for cash would pay for itself on every shuffle.
fn sellable(card: &Card) -> bool {
    !card.good.as_ref().is_some_and(|good| {
        good.effects
            .iter()
            .any(|effect| matches!(effect, Effect::Money { amount } if *amount > 0))
    })
}

impl Game {
    pub fn store_at(&self, node: &str) -> Option<StoreKind> {
        self.data.stores.as_ref()?.at(node)
    }

    fn delivery(&self) -> u32 {
        let every = self.data.stores.as_ref().map_or(1, |s| s.restock_rounds);
        self.round.saturating_sub(1) / every
    }

    /// Rounds, counting this one, until the bookshops change their stock.
    pub fn restock_in(&self) -> u32 {
        let every = self.data.stores.as_ref().map_or(1, |s| s.restock_rounds);
        every - self.round.saturating_sub(1) % every
    }

    /// What a bookshop sells now. It follows from the run and the round alone,
    /// so it can be shown on the map without touching the dice.
    pub fn store_stock(&self, node: &str) -> Vec<String> {
        if self.store_at(node) != Some(StoreKind::Bookshop) {
            return Vec::new();
        }
        let delivery = self.delivery();
        // FNV-1a over everything that makes this delivery unique.
        let mut seed = 0xcbf2_9ce4_8422_2325_u64 ^ self.seed;
        for byte in node.bytes().chain(delivery.to_le_bytes()) {
            seed = (seed ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3);
        }
        let mut pool: Vec<String> = self
            .data
            .cards
            .values()
            .filter(|card| sellable(card))
            .map(|card| card.id.clone())
            .collect();
        let mut rng = Rng::new(seed);
        rng.shuffle(&mut pool);
        self.data
            .deal_by_rarity(&mut rng, &mut pool, self.data.config.draft_choices);
        let mut stock = self.deck_style.draft(&self.data, pool);
        stock.retain(|card| {
            !self
                .sold
                .iter()
                .any(|s| s.node == node && s.delivery == delivery && s.card == *card)
        });
        stock
    }

    /// Every card the student owns, by id. The order says nothing about the draw pile.
    pub fn owned_cards(&self) -> Vec<String> {
        let mut cards: Vec<String> = self
            .hand
            .iter()
            .chain(&self.deck.draw)
            .chain(&self.deck.discard)
            .cloned()
            .collect();
        cards.sort();
        cards
    }

    /// What a store of this kind asks for this card.
    pub fn store_price(&self, kind: StoreKind, card: &str) -> i32 {
        self.data.stores.as_ref().map_or(0, |s| match kind {
            StoreKind::Bookshop => match (&self.data.rarities, self.data.cards.get(card)) {
                (Some(rarities), Some(card)) => rarities.rule(card.rarity).price,
                _ => s.buy_price,
            },
            StoreKind::Recycling => s.remove_price + s.remove_step * self.cards_removed as i32,
        })
    }

    /// The lowest price at a place, for signs and menus.
    pub fn store_price_from(&self, node: &str) -> i32 {
        match self.store_at(node) {
            Some(StoreKind::Recycling) => self.store_price(StoreKind::Recycling, ""),
            Some(StoreKind::Bookshop) => self
                .store_stock(node)
                .iter()
                .map(|card| self.store_price(StoreKind::Bookshop, card))
                .min()
                .unwrap_or(0),
            None => 0,
        }
    }

    pub fn deals_left(&self) -> u32 {
        let most = self.data.stores.as_ref().map_or(0, |s| s.deals);
        most.saturating_sub(self.deals)
    }

    /// Why this card cannot be traded in the store the student is in, if so.
    pub fn store_refusal(&self, card: &str) -> Option<Message> {
        let stores = self.data.stores.as_ref()?;
        let kind = self.store_at(&self.position)?;
        if self.deals_left() == 0 {
            Some(message("store-error-deals"))
        } else if self.student.money <= self.store_price(kind, card) {
            // Spending the last euro means losing the flat.
            Some(message("store-error-money"))
        } else if kind == StoreKind::Recycling && self.owned_cards().len() <= stores.min_deck {
            Some(message("store-error-deck").arg("count", stores.min_deck))
        } else {
            None
        }
    }

    fn deal(&mut self, card: &str) -> Result<StoreKind, Message> {
        if !matches!(self.phase, Phase::Store) {
            return Err(message("core-actions-error-you-can-t-do-that-right-now"));
        }
        match self.store_refusal(card) {
            Some(reason) => Err(reason),
            None => self
                .store_at(&self.position)
                .ok_or_else(|| message("core-actions-error-you-can-t-do-that-right-now")),
        }
    }

    fn pay(&mut self, kind: StoreKind, card: &str) {
        let price = self.store_price(kind, card);
        self.apply_effects(&[Effect::Money { amount: -price }], None);
        self.deals += 1;
    }

    /// Buy a card from `store_stock`.
    pub fn store_buy(&mut self, index: usize) -> ActionResult {
        let node = self.position.clone();
        let card = self
            .store_stock(&node)
            .get(index)
            .cloned()
            .ok_or_else(|| message("core-actions-error-no-such-card"))?;
        let kind = self.deal(&card)?;
        self.pay(kind, &card);
        let delivery = self.delivery();
        self.sold.retain(|s| s.delivery == delivery);
        self.sold.push(Sold {
            node,
            delivery,
            card: card.clone(),
        });
        self.add_card(&card);
        self.settle();
        Ok(())
    }

    /// Give up one copy of a card from `owned_cards` for good.
    pub fn store_remove(&mut self, id: &str) -> ActionResult {
        let kind = self.deal(id)?;
        if kind != StoreKind::Recycling || !self.owned_cards().iter().any(|card| card == id) {
            return Err(message("core-actions-error-no-such-card"));
        }
        self.pay(kind, id);
        self.cards_removed += 1;
        let place = |pile: &[String]| pile.iter().position(|card| card == id);
        if let Some(i) = place(&self.deck.discard) {
            self.deck.discard.remove(i);
        } else if let Some(i) = place(&self.hand) {
            self.hand.remove(i);
        } else if let Some(i) = place(&self.deck.draw) {
            // The deepest copy, so that cards already peeked at stay put.
            let known = self.deck.draw.len() - self.deck_peek.len();
            self.deck.draw.remove(i);
            if i >= known {
                let count = self.deck_peek.len() - 1;
                self.deck_peek = self.deck.draw.iter().rev().take(count).cloned().collect();
            }
        }
        let name = content("card", id, "name", &self.data.cards[id].name);
        self.say(message("store-removed").arg("name", name));
        self.settle();
        Ok(())
    }

    /// Back to the place, where the turn's action is still to be chosen.
    pub fn store_leave(&mut self) -> ActionResult {
        if !matches!(self.phase, Phase::Store) {
            return Err(message("core-actions-error-you-can-t-do-that-right-now"));
        }
        self.phase = Phase::Node;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(kind: StoreKind) -> Game {
        let data = GameData::load(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/data"));
        let mut game = Game::new(Arc::new(data.unwrap()), 1867);
        let stores = game.data.stores.clone().unwrap();
        game.position = match kind {
            StoreKind::Bookshop => stores.bookshops[0].clone(),
            StoreKind::Recycling => stores.recycling[0].clone(),
        };
        game.phase = Phase::Node;
        let option = game
            .node_options()
            .iter()
            .position(|o| o.kind == NodeOptionKind::Store)
            .unwrap();
        game.choose_option(option).unwrap();
        game
    }

    #[test]
    fn trading_keeps_the_action_but_is_limited_per_round() {
        let mut game = at(StoreKind::Bookshop);
        let (round, money) = (game.round, game.student.money);
        let node = game.position.clone();
        let stock = game.store_stock(&node);
        let owned = game.owned_cards().len();
        assert_eq!(stock.len(), 3);
        let price = game.store_price(StoreKind::Bookshop, &stock[1]);
        game.store_buy(1).unwrap();
        assert_eq!(game.student.money, money - price);
        assert_eq!(game.owned_cards().len(), owned + 1);
        assert!(!game.store_stock(&node).contains(&stock[1]));
        game.store_buy(0).unwrap();
        assert!(game.store_buy(0).is_err(), "two deals a round");
        game.store_leave().unwrap();
        assert!(matches!(game.phase, Phase::Node) && game.round == round);
        game.phase = Phase::Store;
        assert!(game.store_buy(0).is_err(), "coming back in changes nothing");
        game.start_round();
        assert_eq!(game.deals_left(), 2);
    }

    #[test]
    fn stock_never_touches_the_dice_and_changes_with_the_delivery() {
        let mut game = at(StoreKind::Bookshop);
        let node = game.position.clone();
        let rng = serde_json::to_value(&game.rng).unwrap();
        let first = game.store_stock(&node);
        game.round = 3;
        assert_eq!((game.store_stock(&node), game.restock_in()), (first.clone(), 1));
        game.round = 4;
        assert_ne!(game.store_stock(&node), first);
        assert_eq!(serde_json::to_value(&game.rng).unwrap(), rng);
        for card in game.store_stock(&node) {
            assert!(sellable(&game.data.cards[&card]));
        }
    }

    #[test]
    fn rare_cards_are_seldom_offered_and_cost_more() {
        use crate::data::Rarity;
        let mut game = at(StoreKind::Bookshop);
        let node = game.position.clone();
        let mut seen = [0usize; 3];
        for seed in 0..600 {
            game.seed = seed;
            for id in game.store_stock(&node) {
                seen[game.data.cards[&id].rarity as usize] += 1;
            }
        }
        let total: usize = seen.iter().sum();
        let share = |rarity: Rarity| seen[rarity as usize] * 100 / total;
        assert!((52..68).contains(&share(Rarity::Common)), "{seen:?}");
        assert!((23..37).contains(&share(Rarity::Uncommon)), "{seen:?}");
        assert!((6..15).contains(&share(Rarity::Rare)), "{seen:?}");
        let price = |rarity| {
            let card = game.data.cards.values().find(|c| c.rarity == rarity).unwrap();
            game.store_price(StoreKind::Bookshop, &card.id)
        };
        assert_eq!(Rarity::ALL.map(price), [60, 100, 170]);
    }

    #[test]
    fn removal_gets_dearer_and_stops_at_the_smallest_deck() {
        let mut game = at(StoreKind::Recycling);
        game.student.money = 5000;
        let card = game.owned_cards()[0].clone();
        let money = game.student.money;
        game.store_remove(&card).unwrap();
        let next = game.owned_cards()[0].clone();
        game.store_remove(&next).unwrap();
        assert_eq!(money - game.student.money, 70 + 100);
        assert_eq!(game.owned_cards().len(), 10);
        game.deals = 0;
        let last = game.owned_cards()[0].clone();
        assert!(game.store_remove(&last).is_err());
    }

    #[test]
    fn removing_a_peeked_card_keeps_a_loadable_save() {
        let mut game = at(StoreKind::Recycling);
        game.apply_effect(&Effect::Peek { amount: 3 }, None);
        let top = game.deck_peek[1].clone();
        game.hand.retain(|card| *card != top);
        game.deck.discard.push("cry_a_little".into());
        game.store_remove(&top).unwrap();
        assert_eq!(game.deck_peek.len(), 2);
        let game = game.snapshot().unwrap().restore(game.data.clone()).unwrap();
        assert_eq!(game.cards_removed, 1);
        assert_eq!(game.deals_left(), 1);
    }

    #[test]
    fn an_unpaid_rent_becomes_debt_and_is_collected_later() {
        let mut game = at(StoreKind::Bookshop);
        game.student.money = 50;
        game.student.housing = game.data.housing_index("room").unwrap();
        game.apply_effects(&[Effect::Money { amount: -420 }], None);
        assert_eq!((game.student.money, game.student.debt), (0, 370));
        game.student.money = 1000;
        game.round = game.data.config.rent_interval - 1;
        game.start_round();
        assert_eq!(game.student.debt, 270);
        // Support, rent of the couch and one instalment.
        assert_eq!(game.student.money, 1000 + 150 - 100 - 100);
        // The collector only takes what is left after the rent, and never the home.
        let home = game.student.housing;
        game.student.money = 10;
        game.round = 2 * game.data.config.rent_interval - 1;
        game.start_round();
        assert_eq!((game.student.money, game.student.debt), (1, 270 - 59));
        assert_eq!(game.student.housing, home);
    }
}
