//! Content must be obtainable and enemy decks must contain valid discourse cards.
use ht_core::{GameData, game::Nationality};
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
fn every_enemy_card_is_used_and_decks_have_attacks() {
    let data = data();
    let used: BTreeSet<&str> = data
        .enemies
        .values()
        .flat_map(|e| e.deck.iter().map(String::as_str))
        .collect();
    for id in data.enemy_cards.keys() {
        assert!(used.contains(id.as_str()), "Unused enemy card: {id}");
    }
    for enemy in data.enemies.values() {
        assert!(
            enemy
                .deck
                .iter()
                .any(|id| data.enemy_cards[id].battle.kind == ht_battle::CardKind::Attack)
        );
    }
    let average = |id: &str| {
        let e = &data.enemies[id];
        e.deck
            .iter()
            .map(|id| data.enemy_cards[id].battle.power as f32)
            .sum::<f32>()
            / e.deck.len() as f32
    };
    assert!(average("thesis_supervisor") > average("christmas_vendor"));
}
