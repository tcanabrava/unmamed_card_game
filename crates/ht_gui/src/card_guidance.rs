//! Card timing guidance, shared by hand styling and the selected-card explanation.
use crate::prelude::*;
use ht_core::data::Card;

pub(crate) fn card_unavailable(phase: &Phase, card: &Card) -> Option<&'static str> {
    match phase {
        Phase::Bus if card.kind == CardKind::Help => None,
        Phase::Bus if card.kind == CardKind::Modifier && card.bus_bonus != 0 => None,
        Phase::Bus => Some(
            "Keep this for an encounter. Only Help and movement modifiers can be played before rolling.",
        ),
        Phase::Encounter(_) if card.kind == CardKind::Modifier && card.roll_bonus == 0 => {
            Some("This modifier is for movement. Play it before rolling movement on a later turn.")
        }
        Phase::Encounter(_) => None,
        Phase::Move { .. } => Some(
            "Movement is already rolled. Choose a destination; cards can be read but not played.",
        ),
        Phase::Node => {
            Some("Choose a place action in the right panel. Cards can be read but not played here.")
        }
        Phase::Draft { .. } => Some("Choose your chapter reward first."),
        Phase::FinalExam(_) => {
            Some("Answer with a memory during the defence. Hand cards cannot be played.")
        }
        Phase::GameOver { .. } => Some("This run has ended."),
    }
}

pub(crate) fn card_hint(state: &UiState, card: &Card) -> String {
    if let Some(reason) = card_unavailable(&state.game.phase, card) {
        return format!("Read only. {reason}");
    }
    match (&state.game.phase, card.kind) {
        (Phase::Encounter(_), CardKind::Modifier) => format!(
            "Selected: roll {:+}. Choose an Action to use it; click again to remove it.", card.roll_bonus
        ),
        (Phase::Encounter(enc), CardKind::Action) => {
            let bonus: i32 = state.selected.iter().filter_map(|i| state.game.hand.get(*i))
                .map(|id| state.data.cards[id].roll_bonus).sum();
            let counter = if card.counters.contains(&enc.intent) { state.data.config.counter_bonus } else { 0 };
            format!("Click again / Enter: d20 {bonus:+} modifiers {counter:+} counter vs {}. The System may oppose the roll.", card.difficulty)
        }
        (Phase::Encounter(_), CardKind::Help) =>
            "Click again / Enter: use Help, block the intent, no roll. Selected modifiers stay in your hand.".into(),
        (Phase::Bus, CardKind::Help) => "Click again / Enter: use Help, no roll. This does not end your turn.".into(),
        (Phase::Bus, CardKind::Modifier) => format!("Click again / Enter: add {:+} to your next movement roll. Roll movement when ready.", card.bus_bonus),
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
