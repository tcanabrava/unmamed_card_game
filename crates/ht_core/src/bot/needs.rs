//! What the student needs right now, and how much an effect helps.

use crate::data::{Effect, Objective};
use crate::game::Game;

/// Current needs, as weights: how much one point of each stat is worth.
pub(crate) struct Needs {
    pub money: f32,
    pub social: f32,
    pub grades: f32,
    pub ects: f32,
    /// Housing tier the objective asks for and we don't have yet.
    pub housing: Option<usize>,
}

impl Needs {
    pub(crate) fn of(game: &Game) -> Self {
        let s = &game.student;
        // Money is urgent when rent is due soon and we can't pay it.
        let cfg = &game.data.config;
        let rent = game.student.rent as f32 * game.season().rent_multiplier;
        let rounds_to_rent = cfg.rent_interval - game.round % cfg.rent_interval;
        let money = if (s.money as f32) < rent + 40.0 && rounds_to_rent <= 2 {
            0.08
        } else if s.money < 150 {
            0.05
        } else if (s.money as f32) < rent * 1.5 {
            0.02
        } else {
            0.008
        };
        let social = match s.social {
            0..=2 => 2.0,
            3..=4 => 0.8,
            _ => 0.25,
        };
        // Grades matter more and more as expulsion gets closer.
        let margin = s.grades - game.data.config.expel_grades;
        let grades = match margin {
            ..=2 => 12.0,
            3..=4 => 4.0,
            5..=6 => 1.5,
            _ => 0.6,
        };
        let mut ects = 0.2;
        let mut housing = None;
        for o in &game.map().objective {
            match o {
                Objective::Ects { at_least } if s.ects < *at_least => ects = 3.0,
                Objective::Housing { at_least } => {
                    let tier = game.data.housing_index(at_least).unwrap_or(0);
                    if s.housing < tier {
                        housing = Some(tier);
                    }
                }
                _ => {}
            }
        }
        Needs { money, social, grades, ects, housing }
    }

    /// Value of applying `effects` now.
    pub(crate) fn value(&self, game: &Game, effects: &[Effect]) -> f32 {
        effects
            .iter()
            .map(|e| match e {
                Effect::Money { amount } => *amount as f32 * self.money,
                Effect::Social { amount } => *amount as f32 * self.social,
                Effect::Grades { amount } => *amount as f32 * self.grades,
                Effect::Ects { amount } => *amount as f32 * self.ects,
                Effect::Draw { amount } => *amount as f32 * 0.4,
                Effect::Bus { amount } => *amount as f32 * 0.15,
                Effect::Rent { amount } => -(*amount as f32) * self.money * 3.0,
                Effect::SetHousing { tier, .. } => {
                    let idx = game.data.housing_index(tier).unwrap_or(0);
                    match self.housing {
                        Some(want) if idx >= want => 25.0,
                        _ if idx > game.student.housing => 3.0,
                        _ => -1.0,
                    }
                }
                _ => 0.0,
            })
            .sum()
    }

    /// Something is about to go wrong, so no shopping.
    pub(crate) fn urgent(&self) -> bool {
        self.social >= 2.0 || self.money >= 0.05 || self.grades >= 4.0
    }

    /// Node types worth walking to, most urgent first.
    pub(crate) fn wanted_node_types(&self) -> &'static [&'static str] {
        if self.social >= 2.0 {
            &["bar", "friend"]
        } else if self.money >= 0.05 {
            &["job", "restaurant"]
        } else if self.housing.is_some() {
            &["residence", "cheap_residence"]
        } else if self.ects >= 3.0 {
            &["university"]
        } else {
            &["university", "job"]
        }
    }
}
