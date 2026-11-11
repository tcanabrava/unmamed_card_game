//! Balance simulation: plays many games with a bot and prints statistics.
//!
//!     cargo run --release -p ht_core --example sim -- [GAMES] [smart|random] [easy|normal|hard] [trace]

use ht_core::bot::{Bot, play_out};
use ht_core::rng::Rng;
use ht_core::{Game, GameData};
use std::collections::BTreeMap;
use std::sync::Arc;

fn main() {
    let mut args = std::env::args().skip(1);
    let games: u64 = args.next().and_then(|s| s.parse().ok()).unwrap_or(1000);
    let bot = match args.next().as_deref() {
        Some("random") => Bot::Random,
        _ => Bot::Smart,
    };
    let option = args.next();
    let difficulty = option
        .as_deref()
        .filter(|value| *value != "trace")
        .unwrap_or("normal");
    let trace = option.as_deref() == Some("trace") || args.next().as_deref() == Some("trace");
    let data = Arc::new(
        GameData::load_difficulty(
            concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/data"),
            difficulty,
        )
        .expect("data loads"),
    );
    let mut endings: BTreeMap<String, u64> = BTreeMap::new();
    let mut chapters = vec![0u64; data.maps.len() + 1];
    let (mut rounds, mut ects) = (0u64, 0i64);
    // enemy name -> (won, lost)
    let mut fights: BTreeMap<String, (u64, u64)> = BTreeMap::new();
    for seed in 0..games {
        let mut game = Game::new(data.clone(), seed);
        let mut rng = Rng::new(seed ^ 0x51u64);
        let end = play_out(&mut game, &mut rng, bot, 50_000);
        *endings
            .entry(
                end.map(|e| e.title().to_string())
                    .unwrap_or("(stuck)".into()),
            )
            .or_default() += 1;
        let exam = matches!(
            end,
            Some(ht_core::data::EndingCause::Graduated | ht_core::data::EndingCause::FailedExam)
        );
        chapters[if exam {
            data.maps.len()
        } else {
            game.map_index
        }] += 1;
        let log = game.drain_log();
        if trace {
            for line in &log {
                println!("{line}");
            }
        }
        for line in log {
            if let Some(name) = line
                .strip_prefix("You beat ")
                .and_then(|l| l.strip_suffix('!'))
            {
                fights.entry(name.to_string()).or_default().0 += 1;
            } else if let Some(name) = line.strip_suffix(" wins. They always do.") {
                fights.entry(name.to_string()).or_default().1 += 1;
            }
        }
        rounds += game.round as u64;
        ects += game.student.ects as i64;
    }
    println!("{games} games, {bot:?} bot, {difficulty}");
    for (e, n) in &endings {
        println!(
            "  {e:<20} {n:>5}  {:>5.1}%",
            *n as f64 * 100.0 / games as f64
        );
    }
    println!(
        "  reached chapter (1-based, {} = Final Exam):",
        data.maps.len() + 1
    );
    for (i, n) in chapters.iter().enumerate() {
        println!("    {}: {:>5.1}%", i + 1, *n as f64 * 100.0 / games as f64);
    }
    println!("  fights per game (won / lost):");
    for (name, (w, l)) in &fights {
        println!(
            "    {name:<28} {:>5.2} / {:>5.2}  ({:>3.0}% won)",
            *w as f64 / games as f64,
            *l as f64 / games as f64,
            *w as f64 * 100.0 / (*w + *l).max(1) as f64
        );
    }
    println!(
        "  average rounds {:.1}, average ECTS {:.1}",
        rounds as f64 / games as f64,
        ects as f64 / games as f64
    );
}
