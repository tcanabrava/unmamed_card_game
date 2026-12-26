use crate::battle::{Battle, Stakes};
use crate::places::{Encounter, Kind, Opponent, Route, Shelter, Stop};
use ht_battle::{Card, Standing};
use ht_core::GameData;
use ht_core::game::{DeckStyle, Nationality};
use ht_core::message::battle_effect;
use ht_dice::Rng;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

const TURNS_PER_DAY: u32 = 4;
const TURNS_PER_SEASON: u32 = 4 * TURNS_PER_DAY;
const POWER_PER_STUDY: i32 = 1;
const BOSS_SHIELD_PER_STUDY: i32 = 3;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Season {
    Summer,
    Autumn,
    Winter,
    Spring,
}

impl Season {
    pub fn at(turn: u32) -> Self {
        [Self::Summer, Self::Autumn, Self::Winter, Self::Spring]
            [(turn / TURNS_PER_SEASON % 4) as usize]
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Summer => "Summer",
            Self::Autumn => "Autumn",
            Self::Winter => "Winter",
            Self::Spring => "Spring",
        }
    }

    fn resolve_bonus(self, academic: bool) -> i32 {
        match self {
            Self::Summer => 0,
            Self::Autumn => 2,
            Self::Winter => 3,
            Self::Spring if academic => 4,
            Self::Spring => 1,
        }
    }

    pub fn difficulty(self) -> &'static str {
        match self {
            Self::Summer => "base difficulty",
            Self::Autumn => "all opponents have +2 resolve",
            Self::Winter => "all opponents have +3 resolve, and rests recover 2 less composure",
            Self::Spring => "professors have +4 resolve and other opponents have +1",
        }
    }

    fn recovery(self, shelter: Shelter) -> i32 {
        shelter.recovery() - if self == Self::Winter { 2 } else { 0 }
    }
}

pub enum Phase {
    Travel,
    Housing(Shelter),
    Study,
    Battle(Box<Battle>),
    Finished(bool),
}

#[derive(Clone, Copy)]
pub struct Lodging {
    shelter: Shelter,
    pub name: &'static str,
}

const STREET: Lodging = Lodging {
    shelter: Shelter::Street,
    name: "the street",
};

pub struct Run {
    pub data: Arc<GameData>,
    pub route: &'static Route,
    pub visited: usize,
    pub turns: u32,
    pub money: i32,
    pub composure: i32,
    pub phase: Phase,
    pub log: Vec<String>,
    /// Presentation events from the last successful card or pass.
    /// Card IDs in playback order, including repeated enemy moves.
    pub last_plays: Vec<(String, ht_battle::PlayedCard)>,
    lodging: Lodging,
    street_next: bool,
    boss_shield: i32,
    deck: Vec<String>,
    upgrades: BTreeMap<String, i32>,
    rng: Rng,
}

impl Run {
    pub fn new(
        data: Arc<GameData>,
        route: &'static Route,
        country: Nationality,
        seed: u64,
    ) -> Result<Self, String> {
        Self::with_deck(data, route, country, seed, DeckStyle::Mixed)
    }

    pub fn with_deck(
        data: Arc<GameData>,
        route: &'static Route,
        country: Nationality,
        seed: u64,
        style: DeckStyle,
    ) -> Result<Self, String> {
        let profile = country.profile();
        let deck = style.starting_deck(&data, &profile.starting_deck)?;
        for stop in route.stops {
            let opponent = match stop.kind {
                Kind::Fight(encounter) => Some(encounter.opponent()),
                Kind::Housing(shelter) => shelter.opponent(),
                Kind::Study => None,
            };
            if let Some(opponent) = opponent
                && !data.enemies.contains_key(opponent.deck)
            {
                return Err(format!(
                    "{} needs the opponent deck '{}'.",
                    stop.name, opponent.deck
                ));
            }
        }
        Ok(Self {
            route,
            visited: 0,
            turns: 0,
            money: profile.starting_money(data.config.start_money),
            composure: data.config.battle_composure,
            data,
            phase: Phase::Travel,
            log: Vec::new(),
            last_plays: Vec::new(),
            lodging: STREET,
            street_next: false,
            boss_shield: 0,
            deck,
            upgrades: BTreeMap::new(),
            rng: Rng::new(seed),
        })
    }

    pub fn current_stop(&self) -> &str {
        match self.visited {
            0 => "Gare Centrale",
            count => self.route.stops[count - 1].name,
        }
    }

    pub fn next_stop(&self) -> Option<Stop> {
        self.route.stops.get(self.visited).copied()
    }

    pub fn day(&self) -> u32 {
        self.turns / TURNS_PER_DAY + 1
    }

    pub fn time(&self) -> &'static str {
        ["Morning", "Afternoon", "Evening", "Night"][(self.turns % TURNS_PER_DAY) as usize]
    }

    pub fn season(&self) -> Season {
        Season::at(self.turns)
    }

    pub fn next_season(&self) -> (Season, u32) {
        let remaining = TURNS_PER_SEASON - self.turns % TURNS_PER_SEASON;
        (Season::at(self.turns + remaining), remaining)
    }

    pub fn rest_place(&self) -> Lodging {
        if self.street_next {
            STREET
        } else {
            self.lodging
        }
    }

    pub fn rest_recovery(&self) -> i32 {
        self.season()
            .recovery(self.rest_place().shelter)
            .min(self.data.config.battle_composure - self.composure)
    }

    pub fn rest(&mut self) -> bool {
        let place = self.rest_place().name;
        let recovery = self.rest_recovery();
        if recovery <= 0 {
            return false;
        }
        self.composure += recovery;
        self.street_next = false;
        self.log.push(format!(
            "You rest at {place} and recover {recovery} composure. Your next stop is still ahead."
        ));
        self.complete_turn();
        true
    }

    pub fn advance(&mut self) {
        let stop = self.next_stop().expect("a stop ahead in the travel phase");
        self.visited += 1;
        self.log.push(format!("You reach {}.", stop.name));
        match stop.kind {
            Kind::Study => self.phase = Phase::Study,
            Kind::Housing(shelter) if shelter <= self.lodging.shelter => {
                self.log
                    .push(format!("You already have access to {}.", self.lodging.name));
                self.complete_turn();
            }
            Kind::Housing(shelter) if shelter.opponent().is_none() => {
                self.lodging = Lodging {
                    shelter,
                    name: stop.name,
                };
                self.log.push(format!("You can now rest at {}.", stop.name));
                self.complete_turn();
            }
            Kind::Housing(shelter) if shelter.price() > self.money => {
                self.log.push(format!(
                    "You need €{} to secure {}.",
                    shelter.price(),
                    shelter.name()
                ));
                self.complete_turn();
            }
            Kind::Housing(shelter) => self.phase = Phase::Housing(shelter),
            Kind::Fight(encounter) => {
                self.start_battle(Stakes::Encounter(encounter), encounter.opponent())
            }
        }
    }

    pub fn try_housing(&mut self, shelter: Shelter) {
        let opponent = shelter
            .opponent()
            .expect("contested lodging has an opponent");
        self.start_battle(Stakes::Housing(shelter), opponent);
    }

    pub fn skip_housing(&mut self) {
        self.log
            .push("You continue without taking the housing offer.".into());
        self.complete_turn();
    }

    pub fn study_options(&self) -> Vec<String> {
        self.deck
            .iter()
            .filter(|id| self.card(id).power < 20)
            .collect::<BTreeSet<_>>()
            .into_iter()
            .cloned()
            .collect()
    }

    /// Current and projected opening shield if this study turn is spent preparing.
    pub fn study_shield(&self) -> (i32, i32) {
        (self.boss_shield, self.boss_shield + BOSS_SHIELD_PER_STUDY)
    }

    pub fn study_card(&self, id: &str) -> Card {
        let mut card = self.card(id);
        card.power += POWER_PER_STUDY;
        card
    }

    pub fn study(&mut self, upgrade: Option<String>) {
        if let Some(id) = upgrade {
            let name = &self.data.cards[&id].name;
            *self.upgrades.entry(id).or_default() += POWER_PER_STUDY;
            self.log
                .push(format!("Every copy of {name} gains 1 power for this run."));
        } else {
            self.boss_shield = self.study_shield().1;
            self.log.push(format!(
                "You prepare your defence. You will now open the boss battle with {} shield.",
                self.boss_shield
            ));
        }
        self.complete_turn();
    }

    pub fn card(&self, id: &str) -> Card {
        let mut card = self.data.cards[id].battle;
        card.power += self.upgrades.get(id).copied().unwrap_or_default();
        card
    }

    fn start_battle(&mut self, stakes: Stakes, mut opponent: Opponent) {
        let academic = matches!(stakes, Stakes::Encounter(encounter) if encounter.academic());
        opponent.resolve += self.season().resolve_bonus(academic);
        let mut battle = Battle::new(
            &self.data,
            self.deck.clone(),
            stakes,
            opponent,
            self.composure,
            &mut self.rng,
        );
        if matches!(stakes, Stakes::Encounter(Encounter::Boss)) {
            battle.fight.player_state.shield = self.boss_shield;
        }
        self.log.push(format!("Battle with {}.", opponent.name));
        self.phase = Phase::Battle(Box::new(battle));
    }

    pub fn roll(&mut self) -> Result<(), &'static str> {
        let Phase::Battle(battle) = &mut self.phase else {
            return Err("No battle is active.");
        };
        battle.fight.roll_player(&mut self.rng)?;
        Ok(())
    }

    pub fn play_card(&mut self, index: usize) -> Result<(), &'static str> {
        let Phase::Battle(battle) = &self.phase else {
            return Err("No battle is active.");
        };
        let id = battle
            .hand
            .get(index)
            .ok_or("Choose a card in your hand.")?;
        let id = id.clone();
        let card = self.card(&id);
        let name = &self.data.cards[&id].name;
        let Phase::Battle(battle) = &mut self.phase else {
            unreachable!();
        };
        let result = battle.play(index, card)?;
        self.log.push(format!(
            "You play {name}. {}",
            battle_effect(card.kind, &result.result).english()
        ));
        self.last_plays = vec![(id, result)];
        self.settle_battle();
        Ok(())
    }

    pub fn pass(&mut self) {
        let Phase::Battle(battle) = &mut self.phase else {
            return;
        };
        self.last_plays.clear();
        for (id, kind, result) in battle.respond(&self.data, &mut self.rng) {
            let name = &self.data.enemy_cards[&id].name;
            self.log.push(format!(
                "{} plays {name}. {}",
                battle.fight.enemy,
                battle_effect(kind, &result.result).english()
            ));
            self.last_plays.push((id, result));
        }
        self.settle_battle();
    }

    fn settle_battle(&mut self) {
        let Phase::Battle(battle) = &self.phase else {
            return;
        };
        let won = match battle.fight.standing() {
            Standing::Continues => return,
            Standing::Won => true,
            Standing::Lost => false,
        };
        self.composure = battle.fight.patience.max(1);
        self.log.push(if won {
            format!("You win against {}.", battle.fight.enemy)
        } else {
            format!("{} wins the battle.", battle.fight.enemy)
        });
        match battle.stakes {
            Stakes::Housing(shelter) if won => {
                let name = self.route.stops[self.visited - 1].name;
                self.lodging = Lodging { shelter, name };
                self.money -= shelter.price();
                self.log
                    .push(format!("You secure {} for €{}.", name, shelter.price()));
            }
            Stakes::Housing(_) => {
                self.street_next = true;
                self.log
                    .push("Your next rest will be on the street.".into());
            }
            Stakes::Encounter(Encounter::MiniJob) if won => {
                self.money += 150;
                self.log.push("You earn €150 from the shift.".into());
            }
            Stakes::Encounter(Encounter::Boss) => {
                self.turns += 1;
                self.phase = Phase::Finished(won);
                return;
            }
            Stakes::Encounter(_) => {}
        }
        self.complete_turn();
    }

    fn complete_turn(&mut self) {
        let previous = self.season();
        self.turns += 1;
        let current = self.season();
        if current != previous {
            self.log.push(format!(
                "{} begins. Expect {}.",
                current.name(),
                current.difficulty()
            ));
        }
        self.phase = Phase::Travel;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::places::ROUTES;
    use std::{path::Path, sync::OnceLock};

    fn new_run(route: usize, country: Nationality) -> Run {
        static DATA: OnceLock<Arc<GameData>> = OnceLock::new();
        let data = DATA.get_or_init(|| {
            Arc::new(
                GameData::load(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/data"))
                    .unwrap(),
            )
        });
        Run::new(data.clone(), &ROUTES[route], country, 42).unwrap()
    }

    #[test]
    fn countries_start_at_gare_and_all_routes_end_with_housing_and_a_boss() {
        for country in Nationality::ALL {
            for route in 0..ROUTES.len() {
                let run = new_run(route, country);
                assert_eq!(run.current_stop(), "Gare Centrale");
                assert_eq!(
                    run.money,
                    country
                        .profile()
                        .starting_money(run.data.config.start_money)
                );
                assert!(matches!(run.route.stops[13].kind, Kind::Housing(_)));
                assert!(matches!(
                    run.route.stops[14].kind,
                    Kind::Fight(Encounter::Boss)
                ));
            }
        }
    }

    #[test]
    fn opening_choice_and_forecasts_work_for_every_route_opponent() {
        for enemy in [
            Encounter::Politics,
            Encounter::MiniJob,
            Encounter::Professor,
            Encounter::Police,
            Encounter::Boss,
        ] {
            let mut run = new_run(0, Nationality::Avelune);
            run.start_battle(Stakes::Encounter(enemy), enemy.opponent());
            let Phase::Battle(battle) = &mut run.phase else {
                panic!()
            };
            assert_eq!(battle.fight.cards_left, 3);
            battle.fight.patience = 50;
            battle.hand = vec![
                "polite_excuse".into(),
                "deep_breath".into(),
                "ask_nicely".into(),
            ];
            run.play_card(0).unwrap();
            assert!(run.roll().is_err());
            run.play_card(0).unwrap();
            let Phase::Battle(battle) = &run.phase else {
                panic!()
            };
            assert_eq!(battle.fight.player_state.combo, 3);
            let remaining = 50 - battle.incoming_damage(&run.data);
            run.pass();
            assert!(run.roll().is_err());
            let Phase::Battle(battle) = &run.phase else {
                panic!()
            };
            assert_eq!(battle.fight.patience, remaining);
            assert_eq!(battle.fight.player_state.combo, 0);
            assert_eq!(battle.fight.cards_left, 3);
        }
    }

    #[test]
    fn housing_loss_forces_one_street_rest_then_restores_the_original_bed() {
        let mut run = new_run(0, Nationality::Avelune);
        run.lodging = Lodging {
            shelter: Shelter::Bridge,
            name: "Pont Adolphe bridge",
        };
        let money = run.money;
        run.advance();
        run.try_housing(Shelter::Couch);
        let Phase::Battle(battle) = &mut run.phase else {
            panic!("expected housing battle")
        };
        battle.fight.patience = 0;
        run.settle_battle();
        assert_eq!(run.turns, 1);
        assert_eq!(run.money, money);
        assert_eq!(run.rest_place().name, "the street");
        run.rest();
        assert_eq!(run.composure, 4);
        assert_eq!(run.rest_place().name, "Pont Adolphe bridge");
        assert_eq!(run.visited, 1);
        assert_eq!(run.turns, 2);
    }

    #[test]
    fn the_clock_and_study_choice_affect_the_boss_after_the_last_rest() {
        let mut run = new_run(1, Nationality::Dovaryn);
        run.visited = 2;
        run.phase = Phase::Study;
        run.study(None);
        run.visited = 13;
        run.turns = 14;
        run.lodging = Lodging {
            shelter: Shelter::Hotel,
            name: "Gare hotel",
        };
        run.advance();
        assert!(matches!(run.phase, Phase::Travel));
        assert_eq!((run.day(), run.time()), (4, "Night"));
        run.composure -= 1;
        assert!(run.rest());
        assert!(!run.rest());
        assert_eq!((run.day(), run.time()), (5, "Morning"));
        assert!(run.season() == Season::Autumn);
        run.advance();
        let Phase::Battle(battle) = &mut run.phase else {
            panic!("expected the boss")
        };
        assert_eq!(battle.fight.resolve, 20);
        assert_eq!(battle.fight.player_state.shield, 3);
        battle.fight.resolve = 0;
        run.settle_battle();
        assert!(matches!(run.phase, Phase::Finished(true)));
        assert_eq!((run.visited, run.turns), (15, 17));
    }
}
