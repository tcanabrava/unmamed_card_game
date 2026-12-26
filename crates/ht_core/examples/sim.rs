//! Balance simulation: plays many games with a bot and prints statistics.
//!
//!     cargo run --release -p ht_core --example sim -- [GAMES] [smart|random] [easy|normal|hard] [trace]
//!     cargo run --release -p ht_core --example sim -- --courses [GAMES] [easy|normal|hard]
//!
//! Anywhere on the line: `--no-stores` plays without stores and debt, for
//! comparison; `--no-clothes` does the same for clothes; `--wear=suit` starts in
//! other clothes; `--data=DIR` tries other rules.

use ht_core::bot::{Bot, play_out};
use ht_core::data::EndingCause;
use ht_core::game::{DeckStyle, Nationality};
use ht_core::rng::Rng;
use ht_core::{Game, GameData};
use std::collections::BTreeMap;
use std::sync::Arc;

fn main() {
    let mut args = std::env::args().skip(1).filter(|arg| arg != "--no-stores" && arg != "--no-clothes" && !arg.starts_with("--data=") && !arg.starts_with("--wear="));
    let first = args.next();
    if first.as_deref() == Some("--courses") {
        let count = args.next().unwrap_or_else(|| "100".into());
        let difficulty = args.next().unwrap_or_else(|| "normal".into());
        let (Ok(count @ 1..), None) = (count.parse::<u64>(), args.next()) else {
            eprintln!("Usage: sim --courses [positive game count] [easy|normal|hard]");
            std::process::exit(2);
        };
        if let Err(error) = courses(count, &difficulty) {
            eprintln!("{error}");
            std::process::exit(2);
        }
        return;
    }
    let games: u64 = first.and_then(|s| s.parse().ok()).unwrap_or(1000);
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
    let data = load(difficulty).expect("data loads");
    let wear = std::env::args().find_map(|arg| arg.strip_prefix("--wear=").map(str::to_owned));
    let mut bought = 0usize;
    let mut endings: BTreeMap<String, u64> = BTreeMap::new();
    let mut chapters = vec![0u64; data.maps.len() + 1];
    let (mut rounds, mut ects) = (0u64, 0i64);
    // enemy name -> (won, lost)
    let mut fights: BTreeMap<String, (u64, u64)> = BTreeMap::new();
    let (mut deck, mut gained, mut removed) = (0usize, 0usize, 0u32);
    let (mut evictions, mut evicted, mut in_debt) = (0usize, 0u64, 0u64);
    // Battles per chapter, in runs that got to the defence.
    let mut battles = vec![0usize; data.maps.len()];
    let mut full = 0usize;
    // Boss fights won and lost in each chapter.
    let mut bosses = vec![(0usize, 0usize); data.maps.len()];
    // Fights against two at once, and against one stranger on the street.
    let mut pairs = (0usize, 0usize);
    for seed in 0..games {
        let mut game = Game::new(data.clone(), seed);
        if let Some(garment) = &wear {
            game.look.garment = garment.clone();
        }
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
        let count = |start: &str| log.iter().filter(|line| line.starts_with(start)).count();
        let times = count("EVICTED");
        evictions += times;
        evicted += u64::from(times > 0);
        gained += count("New card:");
        removed += game.cards_removed;
        bought += count("You change behind the rack");
        deck += game.owned_cards().len();
        in_debt += u64::from(game.student.debt > 0);
        let (mut chapter, mut boss) = (0usize, false);
        let mut pair = false;
        for line in &log {
            chapter += usize::from(line.starts_with("══ Chapter"));
            let slot = &mut bosses[chapter.clamp(1, data.maps.len()) - 1];
            if line.ends_with("are in this together.") {
                pair = true;
            } else if pair && line.starts_with("You beat ") {
                pairs.0 += 1;
                pair = false;
            } else if pair && line.ends_with("They always do.") {
                pairs.1 += 1;
                pair = false;
            }
            if line.starts_with("⚑ ") {
                boss = true;
            } else if boss && line.starts_with("You beat ") {
                slot.0 += 1;
                boss = false;
            } else if boss && line.ends_with("They always do.") {
                slot.1 += 1;
                boss = false;
            }
        }
        if exam {
            full += 1;
            let mut chapter = 0usize;
            for line in &log {
                chapter += usize::from(line.starts_with("══ Chapter"));
                let fought = line.starts_with("You beat ") || line.ends_with("They always do.");
                battles[chapter.clamp(1, data.maps.len()) - 1] += usize::from(fought);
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
    let rates: Vec<_> = bosses
        .iter()
        .map(|(won, lost)| {
            let tries = won + lost;
            format!("{:.0}% of {tries}", *won as f64 * 100.0 / tries.max(1) as f64)
        })
        .collect();
    println!("  boss fights won, by chapter: {}", rates.join(", "));
    println!(
        "  pairs per game {:.2}, won {:.0}%",
        (pairs.0 + pairs.1) as f64 / games as f64,
        pairs.0 as f64 * 100.0 / (pairs.0 + pairs.1).max(1) as f64
    );
    let share = |n: usize| n as f64 / full.max(1) as f64;
    let chapters: Vec<_> = battles
        .iter()
        .map(|n| format!("{:.1}", share(*n)))
        .collect();
    println!(
        "  battles in a full run {:.1} (by chapter: {})",
        share(battles.iter().sum()),
        chapters.join(", ")
    );
    let per = |n: usize| n as f64 / games as f64;
    println!(
        "  deck at the end {:.1} (per game: {:.1} gained, {:.2} thrown away)",
        per(deck),
        per(gained),
        per(removed as usize)
    );
    println!(
        "  clothes bought per game {:.2}",
        per(bought)
    );
    println!(
        "  evictions per game {:.2}, evicted at least once {:.1}%, in debt at the end {:.1}%",
        per(evictions),
        evicted as f64 * 100.0 / games as f64,
        in_debt as f64 * 100.0 / games as f64
    );
}

fn load(difficulty: &str) -> Result<Arc<GameData>, String> {
    let dir = std::env::args()
        .find_map(|arg| arg.strip_prefix("--data=").map(str::to_owned))
        .unwrap_or_else(|| concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/data").into());
    let mut data =
        GameData::load_difficulty(&dir, difficulty).map_err(|errors| errors.join("\n"))?;
    if std::env::args().any(|arg| arg == "--no-clothes") {
        data.garments = None;
    }
    if std::env::args().any(|arg| arg == "--no-stores") {
        data.stores = None;
    }
    Ok(Arc::new(data))
}

/// Match seeds across every actual starting deck and grant. The regular
/// simulation uses the neutral deck for comparison with historical runs.
fn courses(count: u64, difficulty: &str) -> Result<(), String> {
    let data = load(difficulty)?;
    let unit = if count == 1 { "campaign" } else { "campaigns" };
    println!("Smart bot · {difficulty} · {count} {unit} per course and country");
    println!(
        "{:<18} {:<12} {:>9} {:>10} {:>11} {:>10}",
        "Course", "Country", "Exam", "Graduated", "Burnout", "Deadline"
    );
    for style in DeckStyle::ALL {
        for country in Nationality::ALL {
            let mut exams = 0u64;
            let mut graduated = 0u64;
            let mut burnout = 0u64;
            let mut deadline = 0u64;
            for seed in 0..count {
                let mut game = Game::new_with_deck(data.clone(), seed, Some(country), style)?;
                let end = play_out(&mut game, &mut Rng::new(seed ^ 0x51), Bot::Smart, 50_000)
                    .ok_or_else(|| {
                        format!("Unfinished game for {style:?} {country:?} seed {seed}")
                    })?;
                match end {
                    EndingCause::Graduated => graduated += 1,
                    EndingCause::FailedExam => exams += 1,
                    EndingCause::Burnout => burnout += 1,
                    EndingCause::GaveUp => deadline += 1,
                    _ => {}
                }
            }
            let rate = |n: u64| format!("{:.1}%", 100. * n as f64 / count as f64);
            println!(
                "{:<18} {:<12} {:>9} {:>10} {:>11} {:>10}",
                style.course(),
                country.profile().country,
                rate(exams + graduated),
                rate(graduated),
                rate(burnout),
                rate(deadline)
            );
        }
    }
    Ok(())
}
