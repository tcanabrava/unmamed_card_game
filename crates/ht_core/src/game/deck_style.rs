//! Starting deck choices are independent of a country's funding and support.
use super::{GameData, Message, message};
use ht_battle::{Card, CardKind, Twist};
use serde::{Deserialize, Serialize};

#[derive(Default, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DeckStyle {
    #[default]
    Mixed,
    Paperwork,
    Caffeine,
    Union,
}

impl DeckStyle {
    pub const ALL: [Self; 4] = [Self::Mixed, Self::Paperwork, Self::Caffeine, Self::Union];

    // Stable keys for the existing localized resources and legacy --deck arguments.
    fn id(self) -> &'static str {
        match self {
            Self::Mixed => "mixed",
            Self::Paperwork => "paperwork",
            Self::Caffeine => "caffeine",
            Self::Union => "union",
        }
    }

    pub fn course(self) -> &'static str {
        match self {
            Self::Mixed => "liberal-arts",
            Self::Paperwork => "law",
            Self::Caffeine => "computer-science",
            Self::Union => "social-work",
        }
    }

    pub fn name(self) -> Message {
        message(format!("deck-{}-name", self.id()))
    }

    pub fn hint(self) -> Message {
        message(format!("deck-{}-hint", self.id()))
    }

    // Replace cards in place before shuffling. The same seed gives the same
    // positions, opponent plan and die rolls regardless of the choice.
    pub fn starting_deck(self, data: &GameData, base: &[String]) -> Result<Vec<String>, String> {
        base.iter()
            .map(|original| {
                let id = match (self, original.as_str()) {
                    (Self::Paperwork, "ask_nicely") => "bring_a_witness",
                    (Self::Paperwork, "bureaucratic_form") => "ask_in_writing",
                    (Self::Paperwork, "mothers_sacrifice") => "annotated_folder",
                    (Self::Paperwork, "third_coffee") => "rehearsed_commute",
                    (Self::Caffeine, "mothers_sacrifice") => "energy_drink",
                    (Self::Caffeine, "bus_cancelled") => "separate_the_bill",
                    (Self::Caffeine, "polite_excuse") => "ask_for_tap_water",
                    (Self::Caffeine, "show_student_card") => "pretend_you_read_it",
                    (Self::Caffeine, "cry_a_little") => "change_the_subject",
                    (Self::Union, "third_coffee") => "mothers_sacrifice",
                    (Self::Union, "bureaucratic_form") => "ask_for_feedback",
                    (Self::Union, "ask_nicely") => "renters_meeting",
                    (Self::Union, "bus_cancelled") => "silent_library",
                    (Self::Union, "show_student_card") => "shared_flat_viewing",
                    (Self::Union, "polite_excuse") => "hold_the_boundary",
                    (Self::Union, "cry_a_little") => "ask_for_tap_water",
                    (_, id) => id,
                };
                if !data.cards.contains_key(id) {
                    return Err(format!(
                        "Missing student card '{id}' for the {} deck.",
                        self.course()
                    ));
                }
                Ok(id.to_owned())
            })
            .collect()
    }

    pub fn perk(self) -> Message {
        message(format!("battle-course-{}", self.id()))
    }

    /// Completing Arrival earns a permanent opening perk for this course.
    pub fn apply_perk(self, fight: &mut ht_battle::Fight) {
        let student = &mut fight.player_state;
        match self {
            Self::Mixed => student.shield += 1,
            Self::Paperwork => student.files += 1,
            Self::Caffeine => student.temporary += 2,
            Self::Union => student.combo += 1,
        }
    }

    pub fn synergy(self, card: Card) -> bool {
        match self {
            Self::Mixed => false,
            Self::Paperwork => matches!(card.twist, Twist::File | Twist::Appeal),
            Self::Caffeine => {
                card.kind == CardKind::DoubleStrike
                    || matches!(card.twist, Twist::Espresso | Twist::Recover)
            }
            Self::Union => matches!(card.twist, Twist::Recruit | Twist::Rally),
        }
    }

    /// Keep a normal draft if it already offers a matching card. Otherwise
    /// take the first match from the rest of the shuffle, without rerolling.
    pub(super) fn draft(self, data: &GameData, mut pool: Vec<String>) -> Vec<String> {
        let n = data.config.draft_choices.min(pool.len());
        if self != Self::Mixed
            && n > 0
            && let Some(i) = pool
                .iter()
                .position(|id| self.synergy(data.cards[id].battle))
            && i >= n
        {
            pool.swap(n - 1, i);
        }
        pool.truncate(n);
        pool
    }
}

impl std::str::FromStr for DeckStyle {
    type Err = String;

    fn from_str(id: &str) -> Result<Self, Self::Err> {
        Self::ALL
            .into_iter()
            .find(|style| style.course() == id || style.id() == id)
            .ok_or_else(|| {
                format!("Unknown course '{id}'. Choose liberal-arts, law, computer-science or social-work.")
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        Game, Phase,
        game::{GameSave, Nationality},
    };
    use std::sync::Arc;

    fn data() -> Arc<GameData> {
        Arc::new(GameData::load(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/data")).unwrap())
    }

    #[test]
    fn course_names_and_legacy_deck_ids_select_the_same_cards() {
        for style in DeckStyle::ALL {
            assert_eq!(style.course().parse(), Ok(style));
            assert_eq!(style.id().parse(), Ok(style));
            assert!(!style.name().english().contains('⟦'));
        }
        assert!("unknown".parse::<DeckStyle>().is_err());
    }

    #[test]
    fn every_country_keeps_its_support_and_gets_a_playable_combo() {
        let data = data();
        for country in Nationality::ALL {
            let base = &country.profile().starting_deck;
            for style in DeckStyle::ALL {
                let deck = style.starting_deck(&data, base).unwrap();
                assert_eq!(deck.len(), base.len());
                for (id, original) in deck.iter().zip(base) {
                    assert_eq!(data.cards[id].kind, data.cards[original].kind);
                    if data.cards[id].kind == crate::data::CardKind::Help
                        || style == DeckStyle::Mixed
                    {
                        assert_eq!(id, original);
                    }
                }
                let count = |twist| {
                    deck.iter()
                        .filter(|id| data.cards[*id].battle.twist == twist)
                        .count()
                };
                match style {
                    DeckStyle::Mixed => (),
                    DeckStyle::Paperwork => {
                        assert!(count(Twist::File) >= 3 && count(Twist::Appeal) >= 3)
                    }
                    DeckStyle::Caffeine => {
                        assert!(count(Twist::Espresso) >= 2 && count(Twist::Recover) >= 2);
                        assert!(
                            deck.iter()
                                .filter(|id| data.cards[*id].battle.kind == CardKind::DoubleStrike)
                                .count()
                                >= 2
                        );
                    }
                    DeckStyle::Union => {
                        assert!(count(Twist::Recruit) >= 2 && count(Twist::Rally) >= 3)
                    }
                }
                let game = Game::new_with_deck(data.clone(), 42, Some(country), style).unwrap();
                assert_eq!(
                    game.student.money,
                    country.profile().starting_money(data.config.start_money)
                );
                let loaded = game.snapshot().unwrap().restore(data.clone()).unwrap();
                assert_eq!(loaded.deck_style, style);
                assert_eq!(loaded.hand, game.hand);
                assert_eq!(loaded.deck.draw, game.deck.draw);
            }
        }
    }

    #[test]
    fn legacy_snapshot_uses_the_mixed_deck_without_redealing() {
        let data = data();
        let game = Game::new(data.clone(), 42);
        let mut save = serde_json::to_value(game.snapshot().unwrap()).unwrap();
        save["state"].as_object_mut().unwrap().remove("deck_style");
        let loaded = serde_json::from_value::<GameSave>(save)
            .unwrap()
            .restore(data)
            .unwrap();
        assert_eq!(loaded.deck_style, DeckStyle::Mixed);
        assert_eq!(loaded.hand, game.hand);
        assert_eq!(loaded.deck.draw, game.deck.draw);
    }

    #[test]
    fn deck_choice_keeps_the_same_enemy_and_opening_die() {
        let data = data();
        for seed in 0..10 {
            let plan_and_roll = |style| {
                let mut g = Game::practice_with_deck(data.clone(), seed, "police", style).unwrap();
                g.encounter_roll().unwrap();
                let Phase::Encounter(e) = g.phase else {
                    panic!()
                };
                (e.enemy_plan.clone(), e.cards_left)
            };
            let baseline = plan_and_roll(DeckStyle::Mixed);
            for style in DeckStyle::ALL {
                assert_eq!(plan_and_roll(style), baseline);
            }
        }
    }

    #[test]
    fn specialized_drafts_replace_only_the_last_card_when_needed() {
        let data = data();
        let n = data.config.draft_choices;
        let mut pool: Vec<_> = data.cards.keys().cloned().collect();
        for style in DeckStyle::ALL {
            pool.sort_by_key(|id| style.synergy(data.cards[id].battle));
            let original = &pool[..n];
            let offered = style.draft(&data, pool.clone());
            assert_eq!(offered.len(), n);
            if style == DeckStyle::Mixed {
                assert_eq!(offered, original);
                continue;
            }
            assert_eq!(offered[..n - 1], original[..n - 1]);
            assert!(style.synergy(data.cards[&offered[n - 1]].battle));
            assert_eq!(style.draft(&data, offered.clone()), offered);
            assert_eq!(style.draft(&data, original.to_vec()), original);
            pool.reverse();
            assert_eq!(style.draft(&data, pool.clone()), pool[..n]);
        }
    }
}
