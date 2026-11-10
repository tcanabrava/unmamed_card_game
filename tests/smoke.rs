use hostile_takeover::data::EndingCause;
use hostile_takeover::rng::Rng;
use hostile_takeover::{Game, GameData, Phase, bot};
use std::collections::BTreeMap;
use std::sync::Arc;

fn data() -> Arc<GameData> {
    match GameData::load(concat!(env!("CARGO_MANIFEST_DIR"), "/assets/data")) {
        Ok(d) => Arc::new(d),
        Err(errs) => panic!("game data is invalid:\n{}", errs.join("\n")),
    }
}

/// Plays a whole game with the bot. Returns the ending and the full log.
fn run(data: &Arc<GameData>, seed: u64) -> (EndingCause, Vec<String>) {
    let mut game = Game::new(data.clone(), seed);
    let mut rng = Rng::new(seed.wrapping_mul(31));
    let mut log = Vec::new();
    for _ in 0..20_000 {
        log.extend(game.drain_log());
        if !bot::step(&mut game, &mut rng) {
            let Phase::GameOver { cause, .. } = game.phase else { unreachable!() };
            return (cause, log);
        }
    }
    panic!("seed {seed}: game did not finish (stuck in {:?})", game.phase);
}

#[test]
fn shipped_data_is_valid() {
    data();
}

#[test]
fn same_seed_same_game() {
    let d = data();
    assert_eq!(run(&d, 99).1, run(&d, 99).1);
}

#[test]
fn many_games_finish() {
    let d = data();
    let mut endings: BTreeMap<EndingCause, u32> = BTreeMap::new();
    for seed in 0..500 {
        *endings.entry(run(&d, seed).0).or_default() += 1;
    }
    // Run with `cargo test -- --nocapture` to see the distribution.
    println!("Endings over 500 random-bot games: {endings:?}");
}

#[test]
fn broken_data_reports_errors() {
    let dir = std::env::temp_dir().join(format!("ht_bad_data_{}", std::process::id()));
    let src = concat!(env!("CARGO_MANIFEST_DIR"), "/assets/data");
    std::fs::create_dir_all(dir.join("maps")).unwrap();
    for f in std::fs::read_dir(src).unwrap().chain(std::fs::read_dir(format!("{src}/maps")).unwrap()) {
        let f = f.unwrap().path();
        if f.is_file() {
            let rel = f.strip_prefix(src).unwrap();
            std::fs::copy(&f, dir.join(rel)).unwrap();
        }
    }
    let cards = std::fs::read_to_string(dir.join("cards.json")).unwrap();
    std::fs::write(dir.join("cards.json"), cards.replace("\"you_are_late\", \"skip_meeting\"", "\"you_are_lat\"")).unwrap();

    let errs = GameData::load(&dir).unwrap_err();
    std::fs::remove_dir_all(&dir).ok();
    assert!(errs.iter().any(|e| e.contains("you_are_lat")), "{errs:?}");
}

/// A cheating student (money and morale topped up every step) should get
/// through both maps, the draft and the Final Exam. This exercises the
/// late-game code that random play almost never reaches.
#[test]
fn rich_student_reaches_the_exam() {
    let d = data();
    let mut endings: BTreeMap<EndingCause, u32> = BTreeMap::new();
    for seed in 0..100 {
        let mut game = Game::new(d.clone(), seed);
        let mut rng = Rng::new(seed);
        game.data = {
            // A longer deadline so the random walk has time to finish.
            let mut dd = (*d).clone();
            dd.config.deadline_rounds = 400;
            Arc::new(dd)
        };
        let mut steps = 0;
        loop {
            game.student.money = 10_000;
            game.student.social = 10;
            game.student.grades = game.student.grades.max(15);
            if !bot::step(&mut game, &mut rng) {
                break;
            }
            steps += 1;
            assert!(steps < 100_000, "seed {seed} stuck");
        }
        let Phase::GameOver { cause, .. } = game.phase else { unreachable!() };
        *endings.entry(cause).or_default() += 1;
    }
    println!("Rich-student endings: {endings:?}");
    let exams = endings.get(&EndingCause::Graduated).unwrap_or(&0) + endings.get(&EndingCause::FailedExam).unwrap_or(&0);
    assert!(exams > 50, "most rich students should reach the exam: {endings:?}");
}
