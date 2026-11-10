//! Game content loaded from JSON (`assets/data/`).
//!
//! Everything a designer may want to extend lives in JSON. Ids are stable
//! `snake_case` strings that refer to each other; `GameData::load` checks all
//! of them and reports every problem with its file and id.
//!
//! Collections are `BTreeMap`s (not `HashMap`s) so iteration order — and
//! therefore every seeded run — is deterministic.

use serde::Deserialize;
use serde::de::DeserializeOwned;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fs;
use std::path::Path;

// ---------------------------------------------------------------- effects --

/// One change to the world. The same format is used by every file:
/// `{"type": "money", "amount": -50}`.
#[derive(Debug, Clone, Deserialize, PartialEq)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Effect {
    Money { amount: i32 },
    Grades { amount: i32 },
    Social { amount: i32 },
    Ects { amount: i32 },
    /// Damage (negative) to the current enemy's Resolve. Ignored outside encounters.
    Resolve { amount: i32 },
    Draw { amount: u32 },
    /// Bonus (or penalty) to the next bus roll.
    Bus { amount: i32 },
    /// Change the student's current rent (only if they pay rent).
    Rent { amount: i32 },
    /// Move into a housing tier at the current node (only if it is an upgrade).
    SetHousing {
        tier: String,
        #[serde(default)]
        rent: Option<i32>,
    },
    /// Put an enemy on a node (random free node if `node` is omitted).
    SpawnEnemy {
        enemy: String,
        #[serde(default)]
        node: Option<String>,
    },
    MoveTo { node: String },
    /// Evicts the student if their housing tier is `raidable`.
    Raid,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Outcome {
    pub text: String,
    #[serde(default)]
    pub effects: Vec<Effect>,
}

/// A question/answer pair used by the Final Exam.
#[derive(Debug, Clone, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Memory {
    pub question: String,
    pub answer: String,
}

// ------------------------------------------------------------------ cards --

#[derive(Debug, Clone, Copy, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum CardKind {
    /// Roll a d20 against `difficulty`; `good` on success, `bad` on failure.
    Action,
    /// Always gives `good`. No roll.
    Help,
    /// No outcome; changes a roll (`roll_bonus`) and/or the bus (`bus_bonus`).
    Modifier,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Card {
    pub id: String,
    pub kind: CardKind,
    pub name: String,
    pub text: String,
    #[serde(default)]
    pub difficulty: i32,
    /// Enemy intents this card counters (+`counter_bonus` to the roll).
    #[serde(default)]
    pub counters: Vec<String>,
    #[serde(default)]
    pub good: Option<Outcome>,
    #[serde(default)]
    pub bad: Option<Outcome>,
    #[serde(default)]
    pub roll_bonus: i32,
    #[serde(default)]
    pub bus_bonus: i32,
}

/// An enemy's move ("intent"). Its effects hit the student unless blocked.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EnemyCard {
    pub id: String,
    pub name: String,
    pub text: String,
    #[serde(default)]
    pub effects: Vec<Effect>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Enemy {
    pub id: String,
    pub name: String,
    pub text: String,
    pub resolve: i32,
    pub patience: i32,
    pub deck: Vec<String>,
    #[serde(default)]
    pub win: Vec<Effect>,
    #[serde(default)]
    pub lose: Vec<Effect>,
    /// Student cards; one is given at random after a win.
    #[serde(default)]
    pub rewards: Vec<String>,
    #[serde(default)]
    pub memory: Option<Memory>,
}

#[derive(Debug, Clone, Copy, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum SystemKind {
    /// Played on the System's turn.
    Event,
    /// Held in the System's hand and used to spoil the student's rolls.
    Modifier,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SystemCard {
    pub id: String,
    pub kind: SystemKind,
    pub name: String,
    pub text: String,
    #[serde(default)]
    pub effects: Vec<Effect>,
    /// For modifiers: added to the student's roll (so it should be negative).
    #[serde(default)]
    pub amount: i32,
}

/// A rule the Politician puts on a node for a few rounds.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Law {
    pub id: String,
    pub name: String,
    pub text: String,
    /// Applied every time the student arrives at the node.
    #[serde(default)]
    pub on_enter: Vec<Effect>,
    /// If true, the node's actions can't be used while the law is active.
    #[serde(default)]
    pub blocks: bool,
}

// ---------------------------------------------------------------- seasons --

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Periodic {
    pub every: u32,
    pub text: String,
    pub effects: Vec<Effect>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Season {
    pub id: String,
    pub name: String,
    pub text: String,
    #[serde(default)]
    pub bus_modifier: i32,
    #[serde(default = "one")]
    pub rent_multiplier: f32,
    #[serde(default = "one")]
    pub cost_multiplier: f32,
    #[serde(default)]
    pub periodic: Option<Periodic>,
}

fn one() -> f32 {
    1.0
}

// ------------------------------------------------------------------ nodes --

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NodeAction {
    pub label: String,
    #[serde(default)]
    pub text: Option<String>,
    /// Money paid up front (scaled by the season's `cost_multiplier`).
    #[serde(default)]
    pub cost: i32,
    #[serde(default)]
    pub effects: Vec<Effect>,
    /// If set, the action starts an encounter against this enemy.
    #[serde(default)]
    pub encounter: Option<String>,
    /// Extra effects if that encounter is won.
    #[serde(default)]
    pub on_win: Vec<Effect>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NodeType {
    pub id: String,
    pub name: String,
    pub actions: Vec<NodeAction>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MapNode {
    pub id: String,
    pub name: String,
    #[serde(rename = "type")]
    pub kind: String,
    /// Position on screen, for the Bevy map view.
    pub pos: [f32; 2],
    /// Enemy placed on this node when the map loads.
    #[serde(default)]
    pub enemy: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Objective {
    Ects { at_least: i32 },
    Grades { at_least: i32 },
    Money { at_least: i32 },
    Housing { at_least: String },
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Map {
    pub id: String,
    pub name: String,
    pub intro: String,
    pub start: String,
    pub exit: String,
    pub police_start: String,
    pub politician_start: String,
    pub objective: Vec<Objective>,
    pub nodes: Vec<MapNode>,
    pub edges: Vec<[String; 2]>,
    /// Built at load time from `edges`.
    #[serde(skip)]
    pub adjacency: BTreeMap<String, Vec<String>>,
}

impl Map {
    pub fn node(&self, id: &str) -> Option<&MapNode> {
        self.nodes.iter().find(|n| n.id == id)
    }

    pub fn neighbours(&self, id: &str) -> &[String] {
        self.adjacency.get(id).map(Vec::as_slice).unwrap_or(&[])
    }

    /// Shortest number of steps from `from` to every reachable node.
    pub fn distances(&self, from: &str) -> BTreeMap<String, u32> {
        let mut dist = BTreeMap::new();
        let mut queue = VecDeque::new();
        dist.insert(from.to_string(), 0);
        queue.push_back(from.to_string());
        while let Some(n) = queue.pop_front() {
            let d = dist[&n];
            for m in self.neighbours(&n) {
                if !dist.contains_key(m) {
                    dist.insert(m.clone(), d + 1);
                    queue.push_back(m.clone());
                }
            }
        }
        dist
    }
}

// ----------------------------------------------------------------- config --

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HousingTier {
    pub id: String,
    pub name: String,
    pub rent: i32,
    #[serde(default)]
    pub per_round: Vec<Effect>,
    /// No card draw at upkeep while living here.
    #[serde(default)]
    pub no_draw: bool,
    /// Can be lost to a police raid.
    #[serde(default)]
    pub raidable: bool,
    /// Node type where this housing is, when the student is moved into it by
    /// an eviction or a map change.
    #[serde(default)]
    pub home_node_type: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FinalExamConfig {
    pub name: String,
    pub text: String,
    pub resolve: i32,
    pub patience: i32,
    /// d20 + (grades - 10) must reach this.
    pub target: i32,
    /// Recorded at the start of every run, so the log is never empty.
    pub arrival: Memory,
    pub eviction: Memory,
    /// Wrong answers that never happened.
    pub decoys: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    pub deadline_rounds: u32,
    pub season_length: u32,
    pub start_money: i32,
    pub start_grades: i32,
    pub start_social: i32,
    pub start_housing: String,
    pub hand_start: usize,
    pub hand_max: usize,
    /// At the start of an encounter, draw until the hand has this many cards.
    pub encounter_refill: usize,
    pub rent_interval: u32,
    pub expel_grades: i32,
    pub depression_recover: i32,
    pub burnout_rounds: u32,
    pub counter_bonus: i32,
    pub max_modifiers: usize,
    pub system_hand_max: usize,
    pub law_duration: u32,
    pub rest_draw: u32,
    pub rest_social: i32,
    /// Police moves 1dN steps toward the student each System turn.
    pub police_die: u32,
    /// Rounds the Police stay at the station after an encounter.
    pub police_cooldown: u32,
    pub police_enemy: String,
    pub draft_choices: usize,
    /// Map ids in play order. Clearing the last one starts the Final Exam.
    pub maps: Vec<String>,
    pub starting_deck: Vec<String>,
    /// Worst first. Index 0 is the street: losing it ends the game.
    pub housing: Vec<HousingTier>,
    pub final_exam: FinalExamConfig,
}

// ---------------------------------------------------------------- endings --

#[derive(Debug, Clone, Copy, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "snake_case")]
pub enum EndingCause {
    Broke,
    GaveUp,
    Expelled,
    Burnout,
    FailedExam,
    Graduated,
}

impl EndingCause {
    pub const ALL: [EndingCause; 6] = [
        EndingCause::Broke,
        EndingCause::GaveUp,
        EndingCause::Expelled,
        EndingCause::Burnout,
        EndingCause::FailedExam,
        EndingCause::Graduated,
    ];

    pub fn title(self) -> &'static str {
        match self {
            EndingCause::Broke => "Broke",
            EndingCause::GaveUp => "Gave Up",
            EndingCause::Expelled => "Expelled",
            EndingCause::Burnout => "Burnout",
            EndingCause::FailedExam => "Failed the Defence",
            EndingCause::Graduated => "Graduated",
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Ending {
    pub id: String,
    pub cause: EndingCause,
    pub text: String,
}

// --------------------------------------------------------------- GameData --

#[derive(Debug, Clone)]
pub struct GameData {
    pub config: Config,
    pub cards: BTreeMap<String, Card>,
    pub enemy_cards: BTreeMap<String, EnemyCard>,
    pub enemies: BTreeMap<String, Enemy>,
    pub system_cards: BTreeMap<String, SystemCard>,
    pub laws: BTreeMap<String, Law>,
    pub node_types: BTreeMap<String, NodeType>,
    /// In calendar order.
    pub seasons: Vec<Season>,
    pub endings: Vec<Ending>,
    /// In play order (`config.maps`).
    pub maps: Vec<Map>,
}

trait HasId {
    fn id(&self) -> &str;
}

macro_rules! has_id {
    ($($t:ty),*) => { $(impl HasId for $t { fn id(&self) -> &str { &self.id } })* };
}
has_id!(Card, EnemyCard, Enemy, SystemCard, Law, NodeType, Ending);

fn read<T: DeserializeOwned>(dir: &Path, file: &str, errs: &mut Vec<String>) -> Option<T> {
    let path = dir.join(file);
    let text = match fs::read_to_string(&path) {
        Ok(t) => t,
        Err(e) => {
            errs.push(format!("{}: cannot read: {e}", path.display()));
            return None;
        }
    };
    match serde_json::from_str(&text) {
        Ok(v) => Some(v),
        Err(e) => {
            errs.push(format!("{}: {e}", path.display()));
            None
        }
    }
}

fn index<T: HasId>(file: &str, items: Vec<T>, errs: &mut Vec<String>) -> BTreeMap<String, T> {
    let mut map = BTreeMap::new();
    for item in items {
        let id = item.id().to_string();
        if map.insert(id.clone(), item).is_some() {
            errs.push(format!("{file}: duplicate id '{id}'"));
        }
    }
    map
}

impl GameData {
    /// Loads and validates every file in `dir`. On failure returns *all*
    /// problems found, not just the first one.
    pub fn load(dir: impl AsRef<Path>) -> Result<Self, Vec<String>> {
        let dir = dir.as_ref();
        let mut errs = Vec::new();

        let config: Option<Config> = read(dir, "config.json", &mut errs);
        let cards: Option<Vec<Card>> = read(dir, "cards.json", &mut errs);
        let enemy_cards: Option<Vec<EnemyCard>> = read(dir, "enemy_cards.json", &mut errs);
        let enemies: Option<Vec<Enemy>> = read(dir, "enemies.json", &mut errs);
        let system_cards: Option<Vec<SystemCard>> = read(dir, "system_cards.json", &mut errs);
        let laws: Option<Vec<Law>> = read(dir, "laws.json", &mut errs);
        let node_types: Option<Vec<NodeType>> = read(dir, "node_types.json", &mut errs);
        let seasons: Option<Vec<Season>> = read(dir, "seasons.json", &mut errs);
        let endings: Option<Vec<Ending>> = read(dir, "endings.json", &mut errs);

        let mut maps = Vec::new();
        if let Some(config) = &config {
            for id in &config.maps {
                let file = format!("maps/{id}.json");
                if let Some(mut map) = read::<Map>(dir, &file, &mut errs) {
                    if &map.id != id {
                        errs.push(format!("{file}: id is '{}', expected '{id}'", map.id));
                    }
                    for [a, b] in &map.edges {
                        map.adjacency.entry(a.clone()).or_default().push(b.clone());
                        map.adjacency.entry(b.clone()).or_default().push(a.clone());
                    }
                    for list in map.adjacency.values_mut() {
                        list.sort();
                        list.dedup();
                    }
                    maps.push(map);
                }
            }
        }

        // Any parse error makes cross-checking pointless.
        let (
            Some(config),
            Some(cards),
            Some(enemy_cards),
            Some(enemies),
            Some(system_cards),
            Some(laws),
            Some(node_types),
            Some(seasons),
            Some(endings),
        ) = (config, cards, enemy_cards, enemies, system_cards, laws, node_types, seasons, endings)
        else {
            return Err(errs);
        };
        if !errs.is_empty() {
            return Err(errs);
        }

        let data = GameData {
            config,
            cards: index("cards.json", cards, &mut errs),
            enemy_cards: index("enemy_cards.json", enemy_cards, &mut errs),
            enemies: index("enemies.json", enemies, &mut errs),
            system_cards: index("system_cards.json", system_cards, &mut errs),
            laws: index("laws.json", laws, &mut errs),
            node_types: index("node_types.json", node_types, &mut errs),
            seasons,
            endings,
            maps,
        };
        data.validate(&mut errs);
        if errs.is_empty() { Ok(data) } else { Err(errs) }
    }

    pub fn housing_index(&self, id: &str) -> Option<usize> {
        self.config.housing.iter().position(|h| h.id == id)
    }

    fn validate(&self, errs: &mut Vec<String>) {
        let c = &self.config;
        let mut err = |s: String| errs.push(s);

        // config
        if c.housing.is_empty() {
            err("config.json: 'housing' must have at least one tier".into());
        }
        if self.housing_index(&c.start_housing).is_none() {
            err(format!("config.json: start_housing '{}' is not a housing tier", c.start_housing));
        }
        if !self.enemies.contains_key(&c.police_enemy) {
            err(format!("config.json: police_enemy '{}' is not an enemy", c.police_enemy));
        }
        if c.maps.is_empty() {
            err("config.json: 'maps' is empty".into());
        }
        if c.season_length == 0 || c.rent_interval == 0 || c.police_die == 0 {
            err("config.json: season_length, rent_interval and police_die must be > 0".into());
        }
        if c.hand_start > c.hand_max {
            err("config.json: hand_start is bigger than hand_max".into());
        }
        for id in &c.starting_deck {
            if !self.cards.contains_key(id) {
                err(format!("config.json: starting_deck has unknown card '{id}'"));
            }
        }
        let node_types: BTreeSet<&str> = self.node_types.keys().map(String::as_str).collect();
        for h in &c.housing {
            self.check_effects(&h.per_round, &format!("config.json: housing '{}'", h.id), &mut err);
            if let Some(t) = &h.home_node_type
                && !node_types.contains(t.as_str()) {
                    err(format!("config.json: housing '{}': unknown home_node_type '{t}'", h.id));
                }
        }
        if self.cards.len() < c.draft_choices {
            err("config.json: draft_choices is bigger than the number of cards".into());
        }

        // cards
        for card in self.cards.values() {
            let ctx = format!("cards.json: card '{}'", card.id);
            for i in &card.counters {
                if !self.enemy_cards.contains_key(i) {
                    err(format!("{ctx}: counters unknown enemy card '{i}'"));
                }
            }
            match card.kind {
                CardKind::Action => {
                    if card.good.is_none() || card.bad.is_none() {
                        err(format!("{ctx}: action cards need both 'good' and 'bad'"));
                    }
                    if !(1..=20).contains(&card.difficulty) {
                        err(format!("{ctx}: difficulty must be 1..=20"));
                    }
                }
                CardKind::Help => {
                    if card.good.is_none() {
                        err(format!("{ctx}: help cards need 'good'"));
                    }
                }
                CardKind::Modifier => {
                    if card.roll_bonus == 0 && card.bus_bonus == 0 {
                        err(format!("{ctx}: modifiers need roll_bonus or bus_bonus"));
                    }
                }
            }
            for o in card.good.iter().chain(card.bad.iter()) {
                self.check_effects(&o.effects, &ctx, &mut err);
            }
        }

        // enemies
        for e in self.enemy_cards.values() {
            self.check_effects(&e.effects, &format!("enemy_cards.json: '{}'", e.id), &mut err);
        }
        for e in self.enemies.values() {
            let ctx = format!("enemies.json: enemy '{}'", e.id);
            if e.deck.is_empty() {
                err(format!("{ctx}: deck is empty"));
            }
            if e.resolve <= 0 || e.patience <= 0 {
                err(format!("{ctx}: resolve and patience must be > 0"));
            }
            for i in &e.deck {
                if !self.enemy_cards.contains_key(i) {
                    err(format!("{ctx}: deck has unknown enemy card '{i}'"));
                }
            }
            for r in &e.rewards {
                if !self.cards.contains_key(r) {
                    err(format!("{ctx}: rewards has unknown card '{r}'"));
                }
            }
            self.check_effects(&e.win, &ctx, &mut err);
            self.check_effects(&e.lose, &ctx, &mut err);
        }

        // system
        let events = self.system_cards.values().filter(|s| s.kind == SystemKind::Event).count();
        let mods = self.system_cards.values().filter(|s| s.kind == SystemKind::Modifier).count();
        if events == 0 || mods == 0 {
            err("system_cards.json: needs at least one event and one modifier".into());
        }
        for s in self.system_cards.values() {
            let ctx = format!("system_cards.json: '{}'", s.id);
            self.check_effects(&s.effects, &ctx, &mut err);
            if s.kind == SystemKind::Modifier && s.amount >= 0 {
                err(format!("{ctx}: System modifiers must have a negative amount"));
            }
        }
        if self.laws.is_empty() {
            err("laws.json: needs at least one law".into());
        }
        for l in self.laws.values() {
            self.check_effects(&l.on_enter, &format!("laws.json: '{}'", l.id), &mut err);
        }

        // seasons, node types, endings
        if self.seasons.is_empty() {
            err("seasons.json: needs at least one season".into());
        }
        for s in &self.seasons {
            if let Some(p) = &s.periodic {
                let ctx = format!("seasons.json: '{}'", s.id);
                if p.every == 0 {
                    err(format!("{ctx}: periodic.every must be > 0"));
                }
                self.check_effects(&p.effects, &ctx, &mut err);
            }
        }
        for t in self.node_types.values() {
            for a in &t.actions {
                let ctx = format!("node_types.json: '{}' action '{}'", t.id, a.label);
                if let Some(e) = &a.encounter
                    && !self.enemies.contains_key(e) {
                        err(format!("{ctx}: unknown enemy '{e}'"));
                    }
                self.check_effects(&a.effects, &ctx, &mut err);
                self.check_effects(&a.on_win, &ctx, &mut err);
            }
        }
        for cause in EndingCause::ALL {
            if !self.endings.iter().any(|e| e.cause == cause) {
                err(format!("endings.json: no ending for cause {cause:?}"));
            }
        }

        // maps
        for m in &self.maps {
            let file = format!("maps/{}.json", m.id);
            let ids: BTreeSet<&str> = m.nodes.iter().map(|n| n.id.as_str()).collect();
            if ids.len() != m.nodes.len() {
                err(format!("{file}: duplicate node ids"));
            }
            for n in &m.nodes {
                if !node_types.contains(n.kind.as_str()) {
                    err(format!("{file}: node '{}' has unknown type '{}'", n.id, n.kind));
                }
                if let Some(e) = &n.enemy
                    && !self.enemies.contains_key(e) {
                        err(format!("{file}: node '{}' has unknown enemy '{e}'", n.id));
                    }
            }
            for [a, b] in &m.edges {
                for x in [a, b] {
                    if !ids.contains(x.as_str()) {
                        err(format!("{file}: edge uses unknown node '{x}'"));
                    }
                }
            }
            for (what, id) in [
                ("start", &m.start),
                ("exit", &m.exit),
                ("police_start", &m.police_start),
                ("politician_start", &m.politician_start),
            ] {
                if !ids.contains(id.as_str()) {
                    err(format!("{file}: {what} '{id}' is not a node"));
                }
            }
            let reach = m.distances(&m.start);
            for n in &m.nodes {
                if !reach.contains_key(&n.id) {
                    err(format!("{file}: node '{}' can't be reached from the start", n.id));
                }
            }
            for o in &m.objective {
                if let Objective::Housing { at_least } = o
                    && self.housing_index(at_least).is_none() {
                        err(format!("{file}: objective uses unknown housing tier '{at_least}'"));
                    }
            }
        }
    }

    fn check_effects(&self, effects: &[Effect], ctx: &str, err: &mut impl FnMut(String)) {
        let node_exists = |id: &str| self.maps.iter().any(|m| m.node(id).is_some());
        for e in effects {
            match e {
                Effect::SetHousing { tier, .. } if self.housing_index(tier).is_none() => {
                    err(format!("{ctx}: unknown housing tier '{tier}'"))
                }
                Effect::SpawnEnemy { enemy, node } => {
                    if !self.enemies.contains_key(enemy) {
                        err(format!("{ctx}: unknown enemy '{enemy}'"));
                    }
                    if let Some(n) = node
                        && !node_exists(n) {
                            err(format!("{ctx}: unknown node '{n}'"));
                        }
                }
                Effect::MoveTo { node } if !node_exists(node) => {
                    err(format!("{ctx}: unknown node '{node}'"))
                }
                _ => {}
            }
        }
    }
}
