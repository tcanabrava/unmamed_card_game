//! Card timing guidance, shared by hand styling and the selected-card explanation.
use crate::prelude::*;
use ht_core::data::Card;

pub(crate) fn card_unavailable(phase: &Phase, card: &Card) -> Option<UiText> {
    match phase {
        Phase::Bus if card.kind == CardKind::Help => None,
        Phase::Bus if card.kind == CardKind::Modifier && card.bus_bonus != 0 => None,
        Phase::Bus => Some(msg("ui-encounter-only")),
        Phase::Encounter(_) if card.kind == CardKind::Modifier && card.roll_bonus == 0 => {
            Some(msg("ui-movement-only"))
        }
        Phase::Encounter(_) => None,
        Phase::Move { .. } => Some(msg("ui-choose-a-destination")),
        Phase::Node => Some(msg("ui-choose-a-place-action")),
        Phase::Draft { .. } => Some(msg("ui-choose-your-chapter-reward-first")),
        Phase::FinalExam(_) => {
            Some(msg("ui-answer-with-a-memory-during-the-defence-hand-cards-cannot-be-played"))
        }
        Phase::GameOver { .. } => Some(msg("ui-this-run-has-ended")),
    }
}

pub(crate) fn card_hint(state: &UiState, card: &Card) -> UiText {
    if let Some(reason) = card_unavailable(&state.game.phase, card) {
        return msg("card-read-only").arg("reason", reason);
    }
    match (&state.game.phase, card.kind) {
        (Phase::Encounter(_), CardKind::Modifier) => {
            msg("card-selected-modifier").arg("bonus", signed(card.roll_bonus))
        }
        (Phase::Encounter(enc), CardKind::Action) => {
            let bonus: i32 = state
                .selected
                .iter()
                .filter_map(|i| state.game.hand.get(*i))
                .map(|id| state.data.cards[id].roll_bonus)
                .sum();
            let counter = if card.counters.contains(&enc.intent) {
                state.data.config.counter_bonus
            } else {
                0
            };
            msg("card-answer-roll")
                .arg("modifiers", signed(bonus))
                .arg("counter", signed(counter))
                .arg("difficulty", card.difficulty)
        }
        (Phase::Encounter(_), CardKind::Help) => msg("ui-no-roll-modifiers-kept-click-to-play"),
        (Phase::Bus, CardKind::Help) => msg("ui-no-roll-click-to-play"),
        (Phase::Bus, CardKind::Modifier) => {
            msg("card-movement").arg("bonus", signed(card.bus_bonus))
        }
        _ => unreachable!("card_unavailable checks playable phases"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn hand_guidance_matches_core_bus_and_encounter_acceptance() {
        let data = Arc::new(
            GameData::load(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/data")).unwrap(),
        );
        let mut game = Game::new(data.clone(), 1867);
        game.roll_bus().unwrap();
        game.travel("rue_strasbourg").unwrap();
        assert!(matches!(game.phase, Phase::Encounter(_)));
        for card in data.cards.values() {
            let mut encounter = game.clone();
            encounter.hand = vec![card.id.clone()];
            let accepted = if card.kind == CardKind::Modifier {
                // Roll modifiers are selected to accompany an Action, never played alone.
                let action = data
                    .cards
                    .values()
                    .find(|c| c.kind == CardKind::Action)
                    .unwrap();
                encounter.hand.push(action.id.clone());
                encounter.encounter_play(1, &[0]).is_ok()
            } else {
                encounter.encounter_play(0, &[]).is_ok()
            };
            assert_eq!(
                card_unavailable(&game.phase, card).is_none(),
                accepted,
                "encounter: {}",
                card.id
            );
            let mut bus = Game::new(data.clone(), 1867);
            bus.hand = vec![card.id.clone()];
            assert_eq!(
                card_unavailable(&bus.phase, card).is_none(),
                bus.play_card(0).is_ok(),
                "bus: {}",
                card.id
            );
            assert!(card_unavailable(&Phase::Move { steps: 6 }, card).is_some());
            assert!(card_unavailable(&Phase::Node, card).is_some());
        }
    }
}
