use ht_core::data::EndingCause;
use ht_core::rng::Rng;
use ht_core::{Game, GameData, Phase, bot};
use std::collections::BTreeMap;
use std::sync::Arc;

fn data() -> Arc<GameData> {
    match GameData::load(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/data")) {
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
            let Phase::GameOver { cause, .. } = game.phase else {
                unreachable!()
            };
            return (cause, log);
        }
    }
    panic!(
        "seed {seed}: game did not finish (stuck in {:?})",
        game.phase
    );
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
    let src = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/data");
    copy_dir(std::path::Path::new(src), &dir);
    let mut cards: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(dir.join("cards.json")).unwrap()).unwrap();
    cards[0]["battle"]["power"] = 0.into();
    std::fs::write(dir.join("cards.json"), cards.to_string()).unwrap();

    let errs = GameData::load(&dir).unwrap_err();
    std::fs::remove_dir_all(&dir).ok();
    assert!(errs.iter().any(|e| e.contains("battle power")), "{errs:?}");
}

/// A cheating student (money, morale and grades topped up every step),
/// played by the smart bot, should get through all four chapters, the
/// drafts and the Final Exam. This exercises the late-game code.
#[test]
fn rich_student_reaches_the_exam() {
    let d = data();
    let mut endings: BTreeMap<EndingCause, u32> = BTreeMap::new();
    for seed in 0..100 {
        let mut game = Game::new(d.clone(), seed);
        let mut rng = Rng::new(seed);
        let mut steps = 0;
        loop {
            game.student.money = 10_000;
            game.student.social = 10;
            game.student.grades = game.student.grades.max(15);
            if !bot::smart_step(&mut game, &mut rng) {
                break;
            }
            steps += 1;
            assert!(steps < 100_000, "seed {seed} stuck");
        }
        let Phase::GameOver { cause, .. } = game.phase else {
            unreachable!()
        };
        *endings.entry(cause).or_default() += 1;
    }
    println!("Rich-student endings: {endings:?}");
    let exams = endings.get(&EndingCause::Graduated).unwrap_or(&0)
        + endings.get(&EndingCause::FailedExam).unwrap_or(&0);
    assert!(
        exams > 50,
        "most rich students should reach the exam: {endings:?}"
    );
}

/// Balance guard: with sensible play the game must be winnable but hard.
/// Tune `assets/data` with `cargo run --release -p ht_core --example sim`.
#[test]
fn smart_bot_balance() {
    let d = data();
    let games = 400;
    let mut graduated = 0;
    let mut past_summer = 0;
    for seed in 0..games {
        let mut game = Game::new(d.clone(), seed);
        let mut rng = Rng::new(seed ^ 0x51);
        let end = bot::play_out(&mut game, &mut rng, bot::Bot::Smart, 50_000);
        assert!(end.is_some(), "seed {seed}: game did not finish");
        graduated += (end == Some(EndingCause::Graduated)) as u32;
        past_summer += (game.map_index > 0 || end == Some(EndingCause::Graduated)) as u32;
    }
    let rate = graduated as f64 / games as f64;
    println!(
        "smart bot: {:.1}% graduated, {:.1}% past summer",
        rate * 100.0,
        past_summer as f64 * 100.0 / games as f64
    );
    assert!(rate > 0.01, "nobody can win any more: {rate}");
    assert!(rate < 0.5, "the game got too easy: {rate}");
    assert!(
        past_summer as f64 / games as f64 > 0.8,
        "finding a room is too hard"
    );
}

fn copy_dir(from: &std::path::Path, to: &std::path::Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap() {
        let path = entry.unwrap().path();
        let target = to.join(path.file_name().unwrap());
        if path.is_dir() {
            copy_dir(&path, &target);
        } else {
            std::fs::copy(&path, &target).unwrap();
        }
    }
}
