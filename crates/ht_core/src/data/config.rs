//! Balance numbers, housing tiers, the Final Exam and endings.

use super::{Effect, Memory};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Deserialize, Serialize)]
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

#[derive(Debug, Clone, Deserialize, Serialize)]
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

#[derive(Debug, Clone, Deserialize, Serialize)]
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
    #[serde(default = "battle_composure")]
    pub battle_composure: i32,
    pub rent_interval: u32,
    /// Money from home, arriving every `rent_interval` rounds (before rent).
    #[serde(default)]
    pub allowance: i32,
    #[serde(default)]
    pub allowance_text: String,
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

#[derive(Debug, Clone, Copy, Deserialize, PartialEq, Eq, PartialOrd, Ord, Serialize)]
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
            EndingCause::GaveUp => "Out of Time",
            EndingCause::Expelled => "Expelled",
            EndingCause::Burnout => "Burnout",
            EndingCause::FailedExam => "Failed the Defence",
            EndingCause::Graduated => "Graduated",
        }
    }
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Ending {
    pub id: String,
    pub cause: EndingCause,
    pub text: String,
}

fn battle_composure() -> i32 {
    12
}
