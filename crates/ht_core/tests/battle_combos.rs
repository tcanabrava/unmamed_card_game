//! Playable examples from the practice guide, using the live decks and intent AI.
use ht_core::{Game, GameData, Phase, game::EncounterResult};
use std::sync::{Arc, OnceLock};

fn practice(enemy: &str, seed: u64) -> Game {
    static DATA: OnceLock<Arc<GameData>> = OnceLock::new();
    let data = DATA.get_or_init(|| {
        Arc::new(GameData::load(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/data")).unwrap())
    });
    Game::practice_battle(data.clone(), seed, enemy).unwrap()
}

fn incoming(game: &Game) -> i32 {
    let Phase::Encounter(e) = &game.phase else {
        panic!("battle ended early")
    };
    e.incoming_damage(
        e.enemy_plan
            .iter()
            .map(|id| game.data.enemy_cards[id].battle),
    )
}

#[test]
fn police_collect_the_forecast_fine_and_hold_the_coffee() {
    let mut game = practice("police", 42);
    game.hand = [
        "polite_excuse",
        "deep_breath",
        "show_student_card",
        "third_coffee",
        "mothers_sacrifice",
    ]
    .map(String::from)
    .into();
    assert_eq!(incoming(&game), 8);
    game.encounter_play(0, &[]).unwrap();
    game.encounter_play(0, &[]).unwrap();
    assert_eq!(incoming(&game), 3);
    game.encounter_play(0, &[]).unwrap();
    assert_eq!(incoming(&game), 6);
    game.encounter_pass().unwrap();
    let Phase::Encounter(e) = &game.phase else {
        panic!("expected round two")
    };
    assert_eq!((e.patience, e.resolve, e.round), (6, 13, 2));
    assert_eq!(game.hand[0], "third_coffee");
    assert!(game.encounter_play(0, &[]).is_err());
}

#[test]
fn professor_opening_keeps_the_file_for_next_round() {
    let mut game = practice("bad_professor", 1867);
    for (slot, expected) in [(5, 7), (3, 5), (2, 5)] {
        game.encounter_play(slot - 1, &[]).unwrap();
        assert_eq!(incoming(&game), expected);
    }
    game.encounter_pass().unwrap();
    let Phase::Encounter(e) = &game.phase else {
        panic!("expected round two")
    };
    assert_eq!((e.patience, e.resolve, e.player_state.files), (7, 15, 1));
}

#[test]
fn councillor_can_still_be_beaten_despite_the_coffee_crash() {
    let mut game = practice("politician", 115);
    for slot in [4, 3, 1] {
        game.encounter_play(slot - 1, &[]).unwrap();
    }
    game.encounter_pass().unwrap();
    for slot in [3, 2, 1] {
        game.encounter_play(slot - 1, &[]).unwrap();
    }
    assert!(matches!(
        game.drain_battle_feedback().last().unwrap().result,
        Some(EncounterResult::Won)
    ));
}
