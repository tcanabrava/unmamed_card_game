//! Types the game state is made of.

use serde::{Deserialize, Serialize};

use crate::data::*;
use crate::rng::Rng;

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
    pub depressed: bool,
    pub depressed_rounds: u32,
    /// Added to the next bus roll.
    pub bus_bonus: i32,
}

/// A draw pile with a discard pile that is reshuffled in when it runs out.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Pile {
    pub draw: Vec<String>,
    pub discard: Vec<String>,
}

impl Pile {
    pub(crate) fn new(mut cards: Vec<String>, rng: &mut Rng) -> Self {
        rng.shuffle(&mut cards);
        Pile {
            draw: cards,
            discard: Vec::new(),
        }
    }

    pub(crate) fn draw(&mut self, rng: &mut Rng) -> Option<String> {
        if self.draw.is_empty() {
            std::mem::swap(&mut self.draw, &mut self.discard);
            rng.shuffle(&mut self.draw);
        }
        self.draw.pop()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Context {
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
    Police,
    /// From a node action; carries the action's `on_win` effects.
    Action(Vec<Effect>),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RollInfo {
    pub card: String,
    pub roll: u32,
    pub modifiers: i32,
    pub counter: bool,
    pub system_modifier: Option<String>,
    pub total: i32,
    pub difficulty: i32,
    pub success: bool,
}

/// A fight in this game: the `ht_battle` numbers (`enemy`, `resolve`,
/// `patience`, `intent`, reachable directly through deref) plus where it
/// came from and what happens afterwards.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Encounter {
    pub fight: ht_battle::Fight,
    pub context: Context,
    pub source: Source,
    pub last_roll: Option<RollInfo>,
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
    Rest,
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
pub(crate) enum EncounterResult {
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
