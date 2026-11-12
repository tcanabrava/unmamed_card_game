//! Effects: the one format every file uses to change the world.

use serde::{Deserialize, Serialize};

/// One change to the world. The same format is used by every file:
/// `{"type": "money", "amount": -50}`.
#[derive(Debug, Clone, Deserialize, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Effect {
    Money {
        amount: i32,
    },
    Grades {
        amount: i32,
    },
    Social {
        amount: i32,
    },
    Ects {
        amount: i32,
    },
    /// Damage (negative) to the current enemy's Resolve. Ignored outside encounters.
    Resolve {
        amount: i32,
    },
    Draw {
        amount: u32,
    },
    /// Reveal the next cards without drawing or reordering; expires on the next draw.
    Peek {
        amount: u32,
    },
    /// Bonus (or penalty) to the next bus roll.
    Bus {
        amount: i32,
    },
    /// Change the student's current rent (only if they pay rent).
    Rent {
        amount: i32,
    },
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
    MoveTo {
        node: String,
    },
    /// Evicts the student if their housing tier is `raidable`.
    Raid,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Outcome {
    pub text: String,
    #[serde(default)]
    pub effects: Vec<Effect>,
}

/// A question/answer pair used by the Final Exam.
#[derive(Debug, Clone, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Memory {
    pub question: String,
    pub answer: String,
}
