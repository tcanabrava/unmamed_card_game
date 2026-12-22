use crate::places::{Encounter, Opponent, Shelter};
use ht_battle::{Card, CardKind, Fight, PlayedCard, Side, Standing};
use ht_cards::Pile;
use ht_core::GameData;
use ht_dice::Rng;

const HAND_SIZE: usize = 5;

#[derive(Clone, Copy)]
pub(crate) enum Stakes {
    Housing(Shelter),
    Encounter(Encounter),
}

pub struct Battle {
    pub(crate) stakes: Stakes,
    pub art_key: &'static str,
    pub fight: Fight,
    pub initial_resolve: i32,
    pub hand: Vec<String>,
    pub intents: Vec<String>,
    deck: Pile,
    enemy_deck: Pile,
}

impl Battle {
    pub(crate) fn new(
        data: &GameData,
        deck: Vec<String>,
        stakes: Stakes,
        opponent: Opponent,
        composure: i32,
        rng: &mut Rng,
    ) -> Self {
        let enemy_cards = &data.enemies[opponent.deck].deck;
        let mut battle = Self {
            stakes,
            art_key: opponent.deck,
            initial_resolve: opponent.resolve,
            fight: Fight::start(
                opponent.name,
                opponent.resolve,
                composure,
                enemy_cards.clone(),
                rng,
            ),
            hand: Vec::new(),
            intents: Vec::new(),
            deck: Pile::new(deck, rng),
            enemy_deck: Pile::new(enemy_cards.clone(), rng),
        };
        battle.fight.passive = data.enemies[opponent.deck].passive;
        battle.prepare_round(data, rng);
        battle
    }

    fn prepare_round(&mut self, data: &GameData, rng: &mut Rng) {
        self.fight.prepare_round(rng);
        while self.hand.len() < HAND_SIZE {
            let Some(card) = self.deck.draw(rng) else {
                break;
            };
            self.hand.push(card);
        }
        self.intents = (0..self.fight.enemy_cards_left)
            .filter_map(|_| self.enemy_deck.draw(rng))
            .collect();
        self.intents
            .sort_by_key(|id| match data.enemy_cards[id].battle.kind {
                CardKind::Expose | CardKind::PowerTrip | CardKind::Defense => 0,
                CardKind::WebSearch => 1,
                CardKind::CashIn | CardKind::DoubleStrike | CardKind::Attack => 2,
            });
    }

    pub(crate) fn play(&mut self, index: usize, card: Card) -> Result<PlayedCard, &'static str> {
        if index < self.fight.locked_slots() {
            return Err("The police return this card next round");
        }
        let result = self.fight.play_recorded(Side::Player, card)?;
        self.deck.discard.push(self.hand.remove(index));
        Ok(result)
    }

    pub fn incoming_damage(&self, data: &GameData) -> i32 {
        self.fight
            .incoming_damage(self.intents.iter().map(|id| data.enemy_cards[id].battle))
    }

    pub(crate) fn respond(
        &mut self,
        data: &GameData,
        rng: &mut Rng,
    ) -> Vec<(String, CardKind, PlayedCard)> {
        self.fight.begin_enemy_turn();
        let mut moves = Vec::new();
        for id in self.intents.drain(..) {
            let card = &data.enemy_cards[&id];
            let result = self
                .fight
                .play_recorded(Side::Enemy, card.battle)
                .expect("validated enemy card and allowance");
            self.enemy_deck.discard.push(id.clone());
            moves.push((id, card.battle.kind, result));
            if self.fight.standing() == Standing::Lost {
                return moves;
            }
        }
        self.prepare_round(data, rng);
        moves
    }
}
