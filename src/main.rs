//! Entry point. Opens the Bevy map view (when built with the default `gui`
//! feature), or the text-mode game with `--text`. Both drive the same `Game`
//! state machine.
//!
//! Usage: hostile_takeover [--seed N] [--data DIR] [--text] [--auto]

#[cfg(feature = "gui")]
mod gui;

use hostile_takeover::data::CardKind;
use hostile_takeover::game::{Game, Phase};
use hostile_takeover::rng::Rng;
use hostile_takeover::{GameData, bot};
use std::io::{self, BufRead, Write};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

fn main() {
    let mut seed = None;
    let assets = find_assets();
    let mut dir = assets.join("data").to_string_lossy().into_owned();
    let mut auto = false;
    let mut text_mode = !cfg!(feature = "gui");
    let mut screenshot: Option<String> = None;
    let mut bot_steps = 0usize;
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--seed" => seed = args.next().and_then(|s| s.parse().ok()),
            "--data" => dir = args.next().unwrap_or(dir),
            "--auto" => {
                auto = true;
                text_mode = true;
            }
            "--text" => text_mode = true,
            // Developer options for the window (see gui::GuiOptions).
            "--screenshot" => screenshot = args.next(),
            "--bot-steps" => bot_steps = args.next().and_then(|s| s.parse().ok()).unwrap_or(0),
            "-h" | "--help" => {
                println!("Usage: hostile_takeover [--seed N] [--data DIR] [--text] [--auto]");
                println!("  --text   play in the terminal instead of the window");
                println!("  --auto   watch a bot play (in the terminal)");
                return;
            }
            other => {
                eprintln!("Unknown argument: {other}");
                std::process::exit(2);
            }
        }
    }

    let data = match GameData::load(&dir) {
        Ok(d) => Arc::new(d),
        Err(errs) => {
            eprintln!("Could not load game data from '{dir}':");
            for e in errs {
                eprintln!("  - {e}");
            }
            std::process::exit(1);
        }
    };
    let seed = seed.unwrap_or_else(|| {
        SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(0)
    });
    if !text_mode {
        #[cfg(feature = "gui")]
        gui::run(data, seed, gui::GuiOptions { screenshot, bot_steps, assets: assets.clone() });
        #[cfg(not(feature = "gui"))]
        let _ = (screenshot, bot_steps);
        return;
    }
    println!("HOSTILE TAKEOVER — seed {seed}  (type 'help' at any prompt)\n");

    let mut game = Game::new(data, seed);
    if auto {
        let mut rng = Rng::new(seed ^ 0xB07);
        loop {
            print_log(&mut game);
            if !bot::step(&mut game, &mut rng) {
                break;
            }
        }
    } else {
        play(&mut game);
    }
    print_log(&mut game);
    if let Phase::GameOver { cause, text } = &game.phase {
        println!("\n████ {} ████", cause.title().to_uppercase());
        if *cause == hostile_takeover::data::EndingCause::Graduated {
            println!("After {} rounds, our student made it.", game.round);
        } else {
            println!("After {} rounds, our student gave it all up.", game.round);
        }
        println!("{text}");
        println!("\n(seed {})", game.seed);
    }
}

/// The `assets/` folder: next to the working directory (when run from the
/// project), or next to the executable (when shipped).
fn find_assets() -> std::path::PathBuf {
    let mut candidates = vec![std::path::PathBuf::from("assets")];
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent() {
            candidates.push(dir.join("assets"));
        }
    candidates.push(std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("assets"));
    let found = candidates.iter().find(|c| c.join("data").is_dir()).cloned().unwrap_or_else(|| candidates[0].clone());
    std::fs::canonicalize(&found).unwrap_or(found)
}

fn print_log(game: &mut Game) {
    for line in game.drain_log() {
        println!("{line}");
    }
}

fn prompt(text: &str) -> Option<String> {
    print!("{text} > ");
    io::stdout().flush().ok();
    let mut line = String::new();
    match io::stdin().lock().read_line(&mut line) {
        Ok(0) | Err(_) => None, // EOF
        Ok(_) => Some(line.trim().to_lowercase()),
    }
}

/// 1-based number from the player → 0-based index.
fn number(s: &str) -> Option<usize> {
    s.parse::<usize>().ok().filter(|n| *n > 0).map(|n| n - 1)
}

fn play(game: &mut Game) {
    loop {
        print_log(game);
        if game.is_over() {
            return;
        }
        println!();
        let input = match &game.phase {
            Phase::Bus => {
                println!("{}", game.status());
                println!("You are at {}. Goal: {}", game.node_name(&game.position), game.objective_text());
                show_hand(game);
                prompt("[r]oll the bus, or a card number to play a help/bus card")
            }
            Phase::Move { .. } => {
                for (i, (n, d)) in game.destinations().iter().enumerate() {
                    println!("  {:>2}. {} ({} stop{}){}", i + 1, game.node_name(n), d, if *d == 1 { "" } else { "s" }, markers(game, n));
                }
                prompt("Where to?")
            }
            Phase::Node => {
                println!("At {}:", game.node_name(&game.position));
                for (i, o) in game.node_options().iter().enumerate() {
                    println!("  {:>2}. {}{}", i + 1, o.label, if o.available { "" } else { "  ✗" });
                }
                prompt("Choose")
            }
            Phase::Encounter(enc) => {
                let enemy = &game.data.enemies[&enc.enemy];
                let intent = &game.data.enemy_cards[&enc.intent];
                println!("{} — resolve {}, patience {}", enemy.name, enc.resolve, enc.patience);
                println!("Intent: “{}” — {}", intent.name, intent.text);
                println!("{}", game.status());
                show_hand(game);
                prompt("Card number (+ modifier numbers, e.g. '2 5'), [p]ass or [f]lee")
            }
            Phase::Draft { choices } => {
                for (i, c) in choices.iter().enumerate() {
                    println!("  {}. {} — {}", i + 1, game.card_label(c), game.data.cards[c].text);
                }
                prompt("Pick a card")
            }
            Phase::FinalExam(exam) => {
                println!("The Jury (resolve {}, patience {}) asks:", exam.resolve, exam.patience);
                println!("“{}”", exam.question);
                for (i, o) in exam.options.iter().enumerate() {
                    println!("  {}. {}", i + 1, o);
                }
                prompt("Your answer")
            }
            Phase::GameOver { .. } => return,
        };
        let Some(input) = input else { return };
        if input.is_empty() {
            continue;
        }
        match input.as_str() {
            "q" | "quit" => return,
            "help" | "?" => {
                print_help();
                continue;
            }
            "m" | "map" => {
                show_map(game);
                continue;
            }
            "h" | "hand" => {
                show_hand_long(game);
                continue;
            }
            _ => {}
        }
        let result = match &game.phase {
            Phase::Bus => match input.as_str() {
                "r" | "roll" => game.roll_bus(),
                s => number(s).ok_or_else(|| "Type 'r' or a card number.".to_string()).and_then(|i| game.play_card(i)),
            },
            Phase::Move { .. } => {
                let dests = game.destinations();
                match number(&input).and_then(|i| dests.get(i)) {
                    Some((n, _)) => {
                        let n = n.clone();
                        game.travel(&n)
                    }
                    None => Err("Pick a destination number.".into()),
                }
            }
            Phase::Node => number(&input).ok_or_else(|| "Pick an option number.".to_string()).and_then(|i| game.choose_option(i)),
            Phase::Encounter(_) => match input.as_str() {
                "p" | "pass" => game.encounter_pass(),
                "f" | "flee" => game.encounter_flee(),
                s => {
                    let nums: Option<Vec<usize>> = s.split_whitespace().map(number).collect();
                    match nums.as_deref() {
                        Some([card, mods @ ..]) => game.encounter_play(*card, mods),
                        _ => Err("Type a card number (and modifiers), 'p' or 'f'.".into()),
                    }
                }
            },
            Phase::Draft { .. } => number(&input).ok_or_else(|| "Pick a number.".to_string()).and_then(|i| game.choose_draft(i)),
            Phase::FinalExam(_) => number(&input).ok_or_else(|| "Pick a number.".to_string()).and_then(|i| game.exam_answer(i)),
            Phase::GameOver { .. } => return,
        };
        if let Err(e) = result {
            println!("✗ {e}");
        }
    }
}

fn show_hand(game: &Game) {
    let intent = match &game.phase {
        Phase::Encounter(enc) => Some(enc.intent.clone()),
        _ => None,
    };
    println!("Hand ({}/{}):", game.hand.len(), game.data.config.hand_max);
    for (i, id) in game.hand.iter().enumerate() {
        let card = &game.data.cards[id];
        let counter = intent.as_ref().is_some_and(|it| card.counters.contains(it));
        println!(
            "  {:>2}. {}{}",
            i + 1,
            game.card_label(id),
            if counter { format!("  ★ counters! +{}", game.data.config.counter_bonus) } else { String::new() }
        );
    }
}

fn show_hand_long(game: &Game) {
    for (i, id) in game.hand.iter().enumerate() {
        let c = &game.data.cards[id];
        println!("  {:>2}. {} — {}", i + 1, game.card_label(id), c.text);
        if c.kind != CardKind::Modifier {
            if let Some(g) = &c.good {
                println!("        good: {}", g.text);
            }
            if let Some(b) = &c.bad {
                println!("        bad:  {}", b.text);
            }
        }
    }
}

fn markers(game: &Game, node: &str) -> String {
    let mut m = Vec::new();
    if game.position == node {
        m.push("you".to_string());
    }
    if game.student.home.as_deref() == Some(node) {
        m.push("home".into());
    }
    if game.map().exit == node {
        m.push("exit".into());
    }
    if game.police == node {
        m.push("POLICE".into());
    }
    if game.politician == node {
        m.push("politician".into());
    }
    if let Some(e) = game.node_enemies.get(node) {
        m.push(game.data.enemies[e].name.clone());
    }
    if let Some(l) = game.laws.get(node) {
        m.push(format!("law: {}", game.data.laws[&l.law].name));
    }
    if m.is_empty() { String::new() } else { format!("  [{}]", m.join(", ")) }
}

fn show_map(game: &Game) {
    let map = game.map();
    println!("{} — goal: {}", map.name, game.objective_text());
    for n in &map.nodes {
        let links: Vec<String> = map.neighbours(&n.id).iter().map(|x| game.node_name(x)).collect();
        println!("  {}{}\n      → {}", n.name, markers(game, &n.id), links.join(", "));
    }
}

fn print_help() {
    println!(
        "Each round: roll the bus (1d6 stops), travel, then act at the node.\n\
         Encounters: play an action card and roll a d20 against its difficulty.\n\
         Add up to 2 modifier cards to the roll. Cards that ★ counter the enemy's\n\
         intent get a bonus. Success blocks the intent; failure lets it hit you.\n\
         Commands anywhere: 'm' map, 'h' hand with details, 'help', 'q' quit."
    );
}
