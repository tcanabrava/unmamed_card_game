//! The rules: a state machine driven by player actions.
//!
//! The front-end (terminal now, Bevy later) looks at `game.phase`, shows the
//! right choices, and calls one action method. Each action returns
//! `Err(reason)` if it isn't allowed right now, and otherwise advances the
//! game until it needs the player again. Narration is collected in a log that
//! the front-end drains with `drain_log()`.

mod actions;
mod campaign;
pub use campaign::*;
mod deck_style;
pub use deck_style::DeckStyle;
mod effects;
mod encounter;
mod exam;
mod garment;
mod look;
pub use look::Look;
mod pair;
pub use pair::Table;
mod query;
mod save;
mod store;
pub use store::Sold;
pub use save::{GameSave, data_signature};
mod tactics;
pub use tactics::{Signature, enemy_plan};
mod turn;
mod types;

pub use types::*;

use crate::data::*;
use crate::message::{Message, content, msg as message, signed};
use crate::rng::Rng;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::Arc;

#[derive(Debug, Clone)]
pub struct Game {
    pub data: Arc<GameData>,
    pub seed: u64,
    pub travel_mode: TravelMode,
    pub dice_roll: Option<DiceRoll>,
    battle_feedback: Vec<BattleExchange>,
    pub deck_style: DeckStyle,
    pub nationality: Option<Nationality>,
    /// The rules read only the garment; see [`Look`].
    pub look: Look,
    /// Arrival dialogue page; 3 means complete. Legacy runs have no opening dialogue.
    pub story_page: u8,
    /// Seen chapter and first-encounter story beats (front-end flags).
    pub story_seen: u32,
    pub(crate) rng: Rng,
    pub round: u32,
    pub map_index: usize,
    pub position: String,
    pub previous: String,
    pub student: Student,
    pub hand: Vec<String>,
    pub deck: Pile,
    /// Bought since the last delivery.
    pub(crate) sold: Vec<Sold>,
    /// Arrivals since someone last got in the way.
    pub(crate) quiet: u32,
    /// Deals made this round.
    pub(crate) deals: u32,
    /// Cards thrown away in this run; each makes the next one dearer.
    pub cards_removed: u32,
    pub(crate) deck_peek: Vec<String>,
    /// node id -> enemy id
    pub node_enemies: BTreeMap<String, String>,
    pub police: String,
    /// Rounds left before the Police move again.
    pub police_cooldown: u32,
    pub politician: String,
    /// node id -> law
    pub laws: BTreeMap<String, ActiveLaw>,
    system_events: Pile,
    system_modifiers: Pile,
    pub system_hand: Vec<String>,
    pub memories: Vec<Memory>,
    pub phase: Phase,
    log: Vec<Message>,
    pending_end: Option<EndingCause>,
}

impl Game {
    pub fn drain_battle_feedback(&mut self) -> Vec<BattleExchange> {
        std::mem::take(&mut self.battle_feedback)
    }

    pub fn new(data: Arc<GameData>, seed: u64) -> Self {
        let deck = data.config.starting_deck.clone();
        Self::new_run(data, seed, None, DeckStyle::Mixed, deck)
    }
    pub fn new_campaign(
        data: Arc<GameData>,
        seed: u64,
        nationality: Nationality,
    ) -> Result<Self, String> {
        Self::new_with_deck(data, seed, Some(nationality), DeckStyle::Mixed)
    }

    pub fn new_with_deck(
        data: Arc<GameData>,
        seed: u64,
        nationality: Option<Nationality>,
        style: DeckStyle,
    ) -> Result<Self, String> {
        let base = nationality
            .map(|n| &n.profile().starting_deck)
            .unwrap_or(&data.config.starting_deck);
        let deck = style.starting_deck(&data, base)?;
        Ok(Self::new_run(data, seed, nationality, style, deck))
    }

    fn new_run(
        data: Arc<GameData>,
        seed: u64,
        nationality: Option<Nationality>,
        deck_style: DeckStyle,
        starting_deck: Vec<String>,
    ) -> Self {
        let mut rng = Rng::new(seed);
        let cfg = &data.config;
        let housing = data
            .housing_index(&cfg.start_housing)
            .expect("validated on load");
        let ids_of = |kind: SystemKind| -> Vec<String> {
            data.system_cards
                .values()
                .filter(|c| c.kind == kind)
                .map(|c| c.id.clone())
                .collect()
        };
        let starting_money = nationality.map_or(cfg.start_money, |n| {
            n.profile().starting_money(cfg.start_money)
        });
        let deck = Pile::new(starting_deck, &mut rng);
        let system_events = Pile::new(ids_of(SystemKind::Event), &mut rng);
        let system_modifiers = Pile::new(ids_of(SystemKind::Modifier), &mut rng);

        let mut game = Game {
            seed,
            travel_mode: TravelMode::Walk,
            dice_roll: None,
            battle_feedback: Vec::new(),
            nationality,
            look: Look::default(),
            deck_style,
            story_page: if nationality.is_some() { 0 } else { 3 },
            story_seen: 0,
            rng,
            round: 0,
            map_index: 0,
            position: String::new(),
            previous: String::new(),
            student: Student {
                money: starting_money,
                grades: cfg.start_grades,
                social: cfg.start_social,
                ects: 0,
                housing,
                home: None,
                rent: cfg.housing[housing].rent,
                debt: 0,
                injury: 0,
                depressed: false,
                depressed_rounds: 0,
                called_home: false,
                bus_bonus: 0,
            },
            hand: Vec::new(),
            deck,
            sold: Vec::new(),
            quiet: 0,
            deals: 0,
            cards_removed: 0,
            deck_peek: Vec::new(),
            node_enemies: BTreeMap::new(),
            police: String::new(),
            police_cooldown: 0,
            politician: String::new(),
            laws: BTreeMap::new(),
            system_events,
            system_modifiers,
            system_hand: Vec::new(),
            memories: Vec::new(),
            phase: Phase::Bus,
            log: Vec::new(),
            pending_end: None,
            data,
        };
        game.load_map(0);
        for _ in 0..game.data.config.hand_start {
            game.draw_card();
        }
        let mut arrival = game.data.config.final_exam.arrival.clone();
        arrival.answer = arrival
            .answer
            .replace("{starting_money}", &starting_money.to_string());
        game.remember(arrival);
        game.start_round();
        game.settle();
        game
    }

    pub(crate) fn present_roll(&mut self, sides: u32, value: u32, explanation: impl Into<Message>) {
        let sequence = self.dice_roll.as_ref().map_or(1, |r| r.sequence + 1);
        self.dice_roll = Some(DiceRoll {
            sequence,
            sides,
            value,
            explanation: explanation.into(),
        });
    }

    pub(crate) fn say(&mut self, s: impl Into<Message>) {
        self.log.push(s.into());
    }

    /// A chapter opening: banner, intro and goal, one log entry per line.
    pub(crate) fn say_chapter(&mut self, title: Message, intro: Message) {
        self.say(crate::message::msg("core-banner-minor").arg("title", title));
        self.say(intro);
        let goal = self.objective_message();
        self.say(crate::message::msg("core-goal").arg("goal", goal));
    }

    pub(crate) fn set_end(&mut self, cause: EndingCause) {
        if self.pending_end.is_none() {
            self.pending_end = Some(cause);
        }
    }

    /// Turns a pending game-over into the `GameOver` phase. Every public
    /// action ends with this, so effects can end the game from anywhere.
    pub(crate) fn settle(&mut self) {
        let Some(cause) = self.pending_end else {
            return;
        };
        if self.is_over() {
            return;
        }
        let pool: Vec<&Ending> = self
            .data
            .endings
            .iter()
            .filter(|e| e.cause == cause)
            .collect();
        let text = self
            .rng
            .pick(&pool)
            .map(|e| e.text.clone())
            .unwrap_or_default();
        self.phase = Phase::GameOver { cause, text };
    }

    pub(crate) fn remember(&mut self, m: Memory) {
        if !self.memories.iter().any(|x| x.question == m.question) {
            self.memories.push(m);
        }
    }

    pub fn revealed_draw_cards(&self) -> &[String] {
        &self.deck_peek
    }
    pub(crate) fn draw_card(&mut self) -> bool {
        if self.hand.len() >= self.data.config.hand_max {
            return false;
        }
        self.deck_peek.clear();
        match self.deck.draw(&mut self.rng) {
            Some(c) => {
                self.hand.push(c);
                true
            }
            None => false,
        }
    }

    pub(crate) fn add_card(&mut self, id: &str) {
        let name = self.data.cards[id].name.clone();
        if self.hand.len() < self.data.config.hand_max {
            self.hand.push(id.to_string());
            self.say(
                message("core-mod-new-card-in-your-hand")
                    .arg("name", content("card", id, "name", &name)),
            );
        } else {
            self.deck.discard.push(id.to_string());
            self.say(
                message("core-mod-new-card-hand-full-shuffled-into-your-deck")
                    .arg("name", content("card", id, "name", &name)),
            );
        }
    }

    pub(crate) fn discard_from_hand(&mut self, indices: &[usize]) {
        let mut idx = indices.to_vec();
        idx.sort_unstable_by(|a, b| b.cmp(a));
        for i in idx {
            let c = self.hand.remove(i);
            self.deck.discard.push(c);
        }
    }

    pub(crate) fn find_home(&self, tier: usize, from: &str) -> Option<String> {
        let kind = self.data.config.housing[tier].home_node_type.as_ref()?;
        let map = self.map();
        let dist = map.distances(from);
        map.nodes
            .iter()
            .filter(|n| &n.kind == kind)
            .filter_map(|n| dist.get(&n.id).map(|d| (*d, n.id.clone())))
            .min()
            .map(|(_, id)| id)
    }

    pub(crate) fn load_map(&mut self, index: usize) {
        self.map_index = index;
        let map = &self.data.maps[index];
        if !map.has_transit() {
            self.travel_mode = TravelMode::Walk;
        }
        self.position = map.start.clone();
        self.previous = map.start.clone();
        self.police = map.police_start.clone();
        self.politician = map.politician_start.clone();
        self.node_enemies = map
            .enemies
            .iter()
            .filter(|(node, _)| map.node(node).is_some())
            .map(|(node, enemy)| (node.clone(), enemy.clone()))
            .collect();
        self.laws.clear();
        let home_ok = self
            .student
            .home
            .as_ref()
            .is_some_and(|h| map.node(h).is_some());
        if !home_ok {
            let start = map.start.clone();
            self.student.home = self.find_home(self.student.housing, &start);
        }
    }
}

#[cfg(test)]
mod peek_tests {
    use super::*;
    #[test]
    fn smaller_peeks_keep_existing_knowledge_without_adding_their_counts() {
        let data = Arc::new(
            GameData::load(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/data")).unwrap(),
        );
        let mut game = Game::new(data.clone(), 1867);
        let original = game.deck.draw.clone();
        let rng = serde_json::to_value(&game.rng).unwrap();
        for (card, count) in [
            ("peer_mentor", 2),
            ("been_there_before", 3),
            ("peer_mentor", 3),
        ] {
            let index = game.hand.len();
            game.add_card(card);
            game.play_card(index).unwrap();
            let expected: Vec<_> = original.iter().rev().take(count).cloned().collect();
            assert_eq!(game.revealed_draw_cards(), expected);
        }
        assert_eq!(game.deck.draw, original);
        assert_eq!(serde_json::to_value(&game.rng).unwrap(), rng);
        let mut restored = game.snapshot().unwrap().restore(data).unwrap();
        assert_eq!(restored.revealed_draw_cards(), game.revealed_draw_cards());
        assert!(restored.draw_card());
        assert!(restored.revealed_draw_cards().is_empty());
    }

    #[test]
    fn peek_card_reveals_only_the_next_three_without_shuffling_and_survives_save() {
        let data = Arc::new(
            GameData::load(std::path::Path::new(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../assets/data"
            )))
            .unwrap(),
        );
        let mut game = Game::new(data.clone(), 1867);
        assert!(game.revealed_draw_cards().is_empty());
        let original = game.deck.draw.clone();
        let random = serde_json::to_value(&game.rng).unwrap();
        let i = game.hand.len();
        game.add_card("been_there_before");
        game.play_card(i).unwrap();
        let expected: Vec<_> = original.iter().rev().take(3).cloned().collect();
        assert_eq!(game.revealed_draw_cards(), expected);
        assert_eq!(game.deck.draw, original);
        assert_eq!(serde_json::to_value(&game.rng).unwrap(), random);
        let mut saved = serde_json::to_value(game.snapshot().unwrap()).unwrap();
        let mut restored = game.snapshot().unwrap().restore(data.clone()).unwrap();
        assert_eq!(restored.revealed_draw_cards(), expected);
        assert!(restored.draw_card());
        assert!(restored.revealed_draw_cards().is_empty());
        assert_eq!(restored.hand.last(), expected.first());
        saved["state"]["deck_peek"] = serde_json::json!(["not_a_card"]);
        assert!(
            serde_json::from_value::<GameSave>(saved)
                .unwrap()
                .restore(data)
                .is_err()
        );
    }
}
