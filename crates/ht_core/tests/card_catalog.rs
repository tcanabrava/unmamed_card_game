//! Content must appear in normal play, and enemy intents need discoverable counterplay.
use ht_core::{GameData, data::CardKind, game::Nationality};
use std::collections::BTreeSet;

fn data() -> GameData {
    GameData::load(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/data")).unwrap()
}

#[test]
fn every_student_card_has_a_starting_or_encounter_reward_source() {
    let data = data();
    let mut obtainable: BTreeSet<&str> = data
        .config
        .starting_deck
        .iter()
        .map(String::as_str)
        .collect();
    for nationality in Nationality::ALL {
        obtainable.extend(
            nationality
                .profile()
                .starting_deck
                .iter()
                .map(String::as_str),
        );
    }
    for enemy in data.enemies.values() {
        obtainable.extend(enemy.rewards.iter().map(String::as_str));
    }
    let missing: Vec<_> = data
        .cards
        .keys()
        .filter(|id| !obtainable.contains(id.as_str()))
        .collect();
    assert!(
        missing.is_empty(),
        "Cards available only through rare chapter drafts: {missing:?}"
    );
}

#[test]
fn every_enemy_intent_is_used_and_has_a_specialist_action_counter() {
    let data = data();
    let used: BTreeSet<&str> = data
        .enemies
        .values()
        .flat_map(|enemy| enemy.deck.iter().map(String::as_str))
        .collect();
    let countered: BTreeSet<&str> = data
        .cards
        .values()
        .filter(|card| card.kind == CardKind::Action)
        .flat_map(|card| card.counters.iter().map(String::as_str))
        .collect();
    for id in data.enemy_cards.keys() {
        assert!(used.contains(id.as_str()), "Unused enemy intent: {id}");
        assert!(
            countered.contains(id.as_str()),
            "No specialist counter for intent: {id}"
        );
    }
}
