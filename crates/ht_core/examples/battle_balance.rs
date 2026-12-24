//! Reproducible starting-deck practice matches. No campaign rewards or D4 gamble.
use ht_core::{Game, GameData, Phase, bot::smart_step, game::EncounterResult, rng::Rng};
use std::sync::Arc;

fn main() {
    let count = std::env::args()
        .nth(1)
        .map_or(100, |s| s.parse::<u64>().expect("number of deals"));
    assert!(count > 0);
    let style = std::env::args()
        .nth(2)
        .map_or_else(Default::default, |s| s.parse().expect("bachelor course"));
    let data = Arc::new(
        GameData::load(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/data")).unwrap(),
    );
    println!("{:<24}  Wins/{count}   Mean rounds", "Opponent");
    for id in data.enemies.keys() {
        let mut wins = 0;
        let mut rounds = 0;
        for seed in 0..count {
            let mut rng = Rng::new(seed);
            let mut game = Game::practice_with_deck(data.clone(), seed, id, style).unwrap();
            let mut turn = 0;
            while let Phase::Encounter(enc) = &game.phase {
                turn = enc.round;
                assert!(turn < 100, "stalled against {id} on seed {seed}");
                smart_step(&mut game, &mut rng);
            }
            rounds += u64::from(turn);
            match game.drain_battle_feedback().last().unwrap().result {
                Some(EncounterResult::Won) => wins += 1,
                Some(EncounterResult::Lost) => (),
                _ => panic!("missing outcome"),
            }
        }
        println!(
            "{id:<24}  {wins:>5}      {:>5.2}",
            rounds as f64 / count as f64
        );
    }
}
