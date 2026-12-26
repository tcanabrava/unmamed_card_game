//! Types the game state is made of.

use serde::{Deserialize, Serialize};

use crate::data::*;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Student {
    pub money: i32,
    pub grades: i32,
    pub social: i32,
    pub ects: i32,
    /// Index into `config.housing`.
    pub housing: usize,
    /// Node where the student lives (where they can rest), if anywhere.
    pub home: Option<String>,
    pub rent: i32,
    /// Bills nobody could pay yet, collected in instalments on rent days.
    #[serde(default)]
    pub debt: i32,
    /// Health missing at the start of every battle.
    #[serde(default)]
    pub injury: i32,
    pub depressed: bool,
    pub depressed_rounds: u32,
    /// One emergency call for the whole campaign, including across chapters.
    #[serde(default)]
    pub called_home: bool,
    /// Added to the next bus roll.
    pub bus_bonus: i32,
}

pub use ht_cards::Pile;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Context {
    /// Isolated fight without campaign rewards or world turns.
    Practice,
    /// Something was waiting on the node the student arrived at.
    Arrival,
    /// The student chose a node action that is a fight.
    NodeAction,
    /// The police caught the student during the System's turn.
    SystemTurn,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum Source {
    NodeEnemy(String),
    /// Someone who got in the way on arrival.
    Street,
    /// Guards the way out of the chapter.
    Boss,
    Police,
    /// From a node action; carries the action's `on_win` effects.
    Action(Vec<Effect>),
}

/// Shared battle arithmetic plus host-owned enemy deck, hand, visible plan and rewards.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Encounter {
    /// None for a deal already in progress when upgrading a version 2 save.
    #[serde(default)]
    pub season: Option<crate::data::BattleSeason>,
    pub fight: ht_battle::Fight,
    pub context: Context,
    pub source: Source,
    pub enemy_hand: Vec<String>,
    pub enemy_pile: Pile,
    /// The enemy's ordered, visible response for this round.
    pub enemy_plan: Vec<String>,
    /// The other one's cards, in a fight against two.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub partner: Option<super::Table>,
}

impl std::ops::Deref for Encounter {
    type Target = ht_battle::Fight;
    fn deref(&self) -> &ht_battle::Fight {
        &self.fight
    }
}

impl std::ops::DerefMut for Encounter {
    fn deref_mut(&mut self) -> &mut ht_battle::Fight {
        &mut self.fight
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Exam {
    pub resolve: i32,
    pub patience: i32,
    pub question: String,
    pub options: Vec<String>,
    pub(crate) correct: usize,
    pub(crate) asked: Vec<usize>,
}

impl Exam {
    /// What really happened.
    pub fn answer(&self) -> &str {
        &self.options[self.correct]
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum Phase {
    /// Start of the turn: play help/bus cards, then roll the bus.
    Bus,
    /// Pick a destination up to `steps` away.
    Move {
        steps: u32,
    },
    /// Pick a node option.
    Node,
    /// In the store at the current place.
    Store,
    Encounter(Encounter),
    /// Map cleared: choose one of these cards.
    Draft {
        choices: Vec<String>,
    },
    FinalExam(Exam),
    GameOver {
        cause: EndingCause,
        text: String,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum NodeOptionKind {
    Action(usize),
    Store,
    /// Treats every injury.
    Hospital,
    /// Buys and puts on this garment.
    Garment(usize),
    Rest,
    CallHome,
    Exit,
    Leave,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NodeOption {
    pub label: String,
    pub kind: NodeOptionKind,
    pub available: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ActiveLaw {
    pub law: String,
    pub expires: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum EncounterResult {
    Won,
    Lost,
    Fled,
}

pub type ActionResult = Result<(), crate::message::Message>;

/// A presentation event; animation never consumes gameplay randomness.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiceRoll {
    pub sequence: u64,
    pub sides: u32,
    pub value: u32,
    pub explanation: crate::message::Message,
}

/// Exact resolved changes for presentation; never serialized into a saved run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BattleStat {
    /// Health the student starts battles with.
    Health,
    Resolve,
    Composure,
    Shield,
    EnemyShield,
    Growth,
    EnemyGrowth,
    Power,
    EnemyPower,
    Money,
    Grades,
    Social,
    Credits,
    Housing,
    Rent,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BattleChange {
    pub stat: BattleStat,
    pub amount: i32,
}
#[derive(Debug, Clone)]
pub struct BattleExchange {
    pub play: Option<ht_battle::PlayedCard>,
    pub enemy: String,
    pub card: Option<String>,
    pub success: Option<bool>,
    pub roll_sequence: Option<u64>,
    pub result: Option<EncounterResult>,
    pub changes: Vec<BattleChange>,
    pub opponent: bool,
    pub detail: crate::message::Message,
    pub kind: Option<ht_battle::CardKind>,
}
