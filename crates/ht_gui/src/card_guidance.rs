//! Card timing guidance, shared by hand styling and the selected-card explanation.
use crate::prelude::*;
use ht_core::data::Card;

pub(crate) fn card_unavailable(phase: &Phase, card: &Card) -> Option<UiText> {
    match phase {
        Phase::Bus if card.kind == CardKind::Help => None,
        Phase::Bus if card.kind == CardKind::Modifier && card.bus_bonus != 0 => None,
        Phase::Bus => Some(msg("ui-encounter-only")),
        Phase::Encounter(_) => None,
        Phase::Move { .. } => Some(msg("ui-choose-a-destination")),
        Phase::Node | Phase::Store => Some(msg("ui-choose-a-place-action")),
        Phase::Draft { .. } => Some(msg("ui-choose-your-chapter-reward-first")),
        Phase::FinalExam(_) => Some(msg(
            "ui-answer-with-a-memory-during-the-defence-hand-cards-cannot-be-played",
        )),
        Phase::GameOver { .. } => Some(msg("ui-this-run-has-ended")),
    }
}

pub(crate) fn battle_card_text(card: ht_battle::Card) -> UiText {
    use ht_battle::CardKind::*;
    msg(match card.kind {
        CashIn => "battle-card-cash",
        DoubleStrike => "battle-card-double",
        Attack => "battle-card-attack",
        Expose => "battle-card-expose",
        Defense => "battle-card-defense",
        PowerTrip => "battle-card-power-trip",
        WebSearch => "battle-card-web-search",
    })
    .arg("power", card.power)
}
pub(crate) fn card_hint(state: &UiState, card: &Card) -> UiText {
    if let Some(reason) = card_unavailable(&state.game.phase, card) {
        return msg("card-read-only").arg("reason", reason);
    }
    match (&state.game.phase, card.kind) {
        (Phase::Encounter(enc), _) if enc.cards_left == 0 => msg("battle-d4-spent"),
        (Phase::Encounter(enc), _) => msg("battle-card-play").arg("count", enc.cards_left),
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
            encounter.encounter_roll().unwrap();
            let accepted = encounter.encounter_play(0, &[]).is_ok();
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
