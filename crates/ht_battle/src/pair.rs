//! Two opponents in one fight. The one being aimed at fills the usual fields
//! of [`Fight`]; the other waits in [`Fight::partner`]. [`Fight::aim`] swaps
//! them, so every rule and preview for a single opponent keeps working.

use crate::{Card, Fight, Modifiers, Passive, Resolution, Side, Standing};
use ht_dice::Rng;
use serde::{Deserialize, Serialize};

/// What a helper does for the other one, as long as both are standing.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Trick {
    #[default]
    None,
    /// The other one starts every round behind a shield.
    Shelter,
    /// The player starts every round weakened.
    Distraction,
    /// If the player's last card was an attack, the other one hits harder.
    Notes,
}

impl Trick {
    pub const SHIELD: i32 = 3;
    pub const WEAK: i32 = 1;
    pub const NOTES: i32 = 2;
}

/// The opponent who is not being aimed at.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Partner {
    pub enemy: String,
    pub passive: Passive,
    pub trick: Trick,
    pub resolve: i32,
    pub initial_resolve: i32,
    pub state: Modifiers,
    pub cards_left: u32,
    /// The announced reply, so that totals include both opponents.
    pub plan: Vec<Card>,
    deck: Vec<String>,
}

impl Partner {
    /// Panics if the deck is empty.
    pub fn new(
        enemy: impl Into<String>,
        passive: Passive,
        trick: Trick,
        resolve: i32,
        deck: Vec<String>,
    ) -> Self {
        assert!(!deck.is_empty(), "an enemy needs at least one intent");
        Self {
            enemy: enemy.into(),
            passive,
            trick,
            resolve,
            initial_resolve: resolve,
            state: Modifiers::default(),
            cards_left: 0,
            plan: Vec::new(),
            deck,
        }
    }

    pub fn deck(&self) -> &[String] {
        &self.deck
    }
}

impl Fight {
    /// Aim at the other opponent. Costs nothing. False if there is only one.
    pub fn aim(&mut self) -> bool {
        use std::mem::swap;
        let Some(other) = &mut self.partner else {
            return false;
        };
        swap(&mut self.enemy, &mut other.enemy);
        swap(&mut self.passive, &mut other.passive);
        swap(&mut self.trick, &mut other.trick);
        swap(&mut self.resolve, &mut other.resolve);
        swap(&mut self.initial_resolve, &mut other.initial_resolve);
        swap(&mut self.enemy_state, &mut other.state);
        swap(&mut self.enemy_cards_left, &mut other.cards_left);
        swap(&mut self.plan, &mut other.plan);
        swap(&mut self.deck, &mut other.deck);
        true
    }

    /// Once one of them is down, the other steps up, angry. The announced
    /// cards of the fallen one are gone.
    pub fn promote(&mut self) -> bool {
        if self.resolve > 0 || !self.aim() {
            return false;
        }
        self.partner = None;
        self.trick = Trick::None;
        self.enemy_state.power = self.enemy_state.power.saturating_add(self.anger);
        true
    }

    /// Either opponent watches the player's hand and hours.
    pub(crate) fn watched_by(&self, passive: Passive) -> bool {
        self.passive == passive
            || (self.resolve > 0 && self.partner.as_ref().is_some_and(|p| p.passive == passive))
    }

    pub(crate) fn roll_replies(&mut self, rng: &mut Rng) {
        if self.partner.is_none() {
            self.enemy_cards_left = rng.die(4).max(self.pressure.minimum_reply);
            return;
        }
        // They share one turn: two to four cards between them.
        self.enemy_cards_left = rng.die(2);
        if let Some(other) = &mut self.partner {
            other.cards_left = rng.die(2);
        }
    }

    /// The helper's trick at the start of a round.
    pub(crate) fn play_tricks(&mut self) {
        let Some(other) = &mut self.partner else {
            return;
        };
        for (trick, helped) in [
            (self.trick, &mut other.state),
            (other.trick, &mut self.enemy_state),
        ] {
            match trick {
                Trick::Shelter => helped.shield += Trick::SHIELD,
                Trick::Distraction => self.player_state.weak += Trick::WEAK,
                Trick::Notes | Trick::None => {}
            }
        }
    }

    /// Taken once: the flag is cleared, so a forecast from playback agrees.
    pub(crate) fn read_notes(&mut self) {
        let attacked = std::mem::take(&mut self.player_state.last_was_attack);
        let Some(other) = self.partner.as_mut().filter(|_| attacked) else {
            return;
        };
        if self.trick == Trick::Notes {
            other.state.combo += Trick::NOTES;
        }
        if other.trick == Trick::Notes {
            self.enemy_state.combo += Trick::NOTES;
        }
    }

    /// What each will do: first the one being aimed at, with `plan`, then the
    /// partner. If the first one is already down, only the survivor replies.
    pub fn replies(
        &self,
        plan: impl IntoIterator<Item = Card>,
    ) -> (Vec<Resolution>, Vec<Resolution>) {
        let mut preview = self.clone();
        let fallen = preview.promote();
        preview.begin_enemy_turn();
        let mut strike = |cards: Vec<Card>| -> Vec<Resolution> {
            let mut results = Vec::new();
            for card in cards {
                match preview.play(Side::Enemy, card) {
                    Ok(result) => results.push(result),
                    Err(_) => break,
                }
            }
            if preview.standing() == Standing::Continues {
                preview.aim();
            }
            results
        };
        let first = if fallen {
            Vec::new()
        } else {
            strike(plan.into_iter().collect())
        };
        let second = if fallen {
            self.partner.as_ref().map(|p| p.plan.clone())
        } else {
            self.partner
                .as_ref()
                .filter(|_| {
                    first.iter().map(|r| r.damage).sum::<i32>() < self.patience
                })
                .map(|p| p.plan.clone())
        };
        let second = second.map(strike).unwrap_or_default();
        (first, second)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::CardKind::{self, *};

    fn card(kind: CardKind, power: i32) -> Card {
        Card::new(kind, power)
    }

    fn pair(trick: Trick) -> Fight {
        let mut f = Fight::start("boss", 10, 12, vec!["a".into()], &mut Rng::new(1));
        f.anger = 1;
        f.partner = Some(Box::new(Partner::new(
            "helper",
            Passive::None,
            trick,
            6,
            vec!["b".into()],
        )));
        f.prepare_round(&mut Rng::new(2));
        f.enemy_cards_left = 2;
        f.plan = vec![card(Attack, 3)];
        let p = f.partner.as_mut().unwrap();
        p.cards_left = 2;
        p.plan = vec![card(Attack, 2)];
        f
    }

    #[test]
    fn aiming_is_free_and_reversible_and_both_replies_count() {
        let f = pair(Trick::None);
        let mut other = f.clone();
        assert!(other.aim());
        assert_eq!((other.enemy.as_str(), other.resolve), ("helper", 6));
        assert_eq!(other.cards_left, f.cards_left);
        assert_eq!(f.incoming_damage(f.plan.clone()), 5);
        assert_eq!(other.incoming_damage(other.plan.clone()), 5);
        assert!(other.aim());
        assert_eq!(other, f);
        assert!(!Fight::start("one", 5, 5, vec!["a".into()], &mut Rng::new(1)).aim());
    }

    #[test]
    fn one_falls_with_the_promised_cards_and_the_other_gets_angry() {
        let mut f = pair(Trick::Shelter);
        assert_eq!(f.enemy_state.shield, Trick::SHIELD);
        f.aim();
        f.play(Side::Player, card(Attack, 9)).unwrap();
        assert_eq!((f.resolve, f.standing()), (0, Standing::Continues));
        // The preview already knows who is left: 3, and 1 for the anger.
        assert_eq!(f.forecast(f.plan.clone()).count(), 0);
        assert_eq!(f.incoming_damage(f.plan.clone()), 4);
        assert!(f.promote() && !f.promote());
        assert_eq!((f.enemy.as_str(), f.partner.is_none()), ("boss", true));
        assert_eq!(f.incoming_damage(f.plan.clone()), 4);
        // The helper is gone, so nobody shelters the survivor next round.
        f.begin_enemy_turn();
        f.prepare_round(&mut Rng::new(3));
        assert_eq!(f.enemy_state.shield, 0);
        f.play(Side::Player, card(Attack, 20)).unwrap();
        assert_eq!(f.standing(), Standing::Won);
    }

    #[test]
    fn a_shield_covers_both_replies_only_once() {
        let mut f = pair(Trick::None);
        f.play(Side::Player, card(Defense, 4)).unwrap();
        assert_eq!(f.incoming_damage(f.plan.clone()), 1);
        let (first, second) = f.replies(f.plan.clone());
        assert_eq!((first[0].blocked, second[0].blocked), (3, 1));
    }

    #[test]
    fn distraction_weakens_and_notes_punish_a_last_word() {
        assert_eq!(pair(Trick::Distraction).player_state.weak, Trick::WEAK);
        let mut f = pair(Trick::Notes);
        f.play(Side::Player, card(Attack, 1)).unwrap();
        assert_eq!(f.incoming_damage(f.plan.clone()), 5 + Trick::NOTES);
        let mut guarded = f.clone();
        guarded.play(Side::Player, card(Expose, 1)).unwrap();
        // Expose takes one off the front opponent's hit and hides the note.
        assert_eq!(guarded.incoming_damage(guarded.plan.clone()), 4);
        // Forecasting again after the turn began adds nothing.
        f.begin_enemy_turn();
        assert_eq!(f.incoming_damage(f.plan.clone()), 5 + Trick::NOTES);
    }

    #[test]
    fn the_real_replies_match_the_forecast() {
        for trick in [Trick::Shelter, Trick::Distraction, Trick::Notes] {
            let mut f = pair(trick);
            f.play(Side::Player, card(Defense, 1)).unwrap();
            f.play(Side::Player, card(Attack, 1)).unwrap();
            let promised = f.incoming_damage(f.plan.clone());
            f.begin_enemy_turn();
            for _ in 0..2 {
                for card in std::mem::take(&mut f.plan) {
                    f.play(Side::Enemy, card).unwrap();
                }
                f.aim();
            }
            assert_eq!(12 - f.patience, promised, "{trick:?}");
            assert_eq!(f.enemy, "boss");
        }
    }
}
