//! The interactive loop: show the current phase, read a command, act.

use crate::view::*;
use ht_core::game::{Game, Phase};
use std::io::{self, BufRead, Write};

pub(crate) fn prompt(text: &str) -> Option<String> {
    print!("{text} > ");
    io::stdout().flush().ok();
    let mut line = String::new();
    match io::stdin().lock().read_line(&mut line) {
        Ok(0) | Err(_) => None, // EOF
        Ok(_) => Some(line.trim().to_lowercase()),
    }
}

/// 1-based number from the player → 0-based index.
pub(crate) fn number(s: &str) -> Option<usize> {
    s.parse::<usize>().ok().filter(|n| *n > 0).map(|n| n - 1)
}

pub(crate) fn play(game: &mut Game) {
    loop {
        print_log(game);
        if game.is_over() {
            return;
        }
        println!();
        let input = match &game.phase {
            Phase::Bus => {
                println!("{}", game.status());
                println!(
                    "You are at {}. Goal: {}",
                    game.node_name(&game.position),
                    game.objective_text()
                );
                show_hand(game);
                prompt("[r]oll the bus, or a card number to play a help/bus card")
            }
            Phase::Move { .. } => {
                for (i, (n, d)) in game.destinations().iter().enumerate() {
                    println!(
                        "  {:>2}. {} ({} point{}){}",
                        i + 1,
                        game.node_name(n),
                        d,
                        if *d == 1 { "" } else { "s" },
                        markers(game, n)
                    );
                }
                prompt("Where to? [t] toggles walking/transit")
            }
            Phase::Node => {
                println!("At {}:", game.node_name(&game.position));
                for (i, o) in game.node_options().iter().enumerate() {
                    println!(
                        "  {:>2}. {}{}",
                        i + 1,
                        o.label,
                        if o.available { "" } else { "  ✗" }
                    );
                }
                prompt("Choose")
            }
            Phase::Encounter(enc) => {
                let enemy = &game.data.enemies[&enc.enemy];
                let intent = &game.data.enemy_cards[&enc.intent];
                println!(
                    "{} — resolve {}, patience {}",
                    enemy.name, enc.resolve, enc.patience
                );
                println!("Intent: “{}” — {}", intent.name, intent.text);
                println!("{}", game.status());
                show_hand(game);
                prompt("Card number (+ modifier numbers, e.g. '2 5'), [p]ass or [f]lee")
            }
            Phase::Draft { choices } => {
                for (i, c) in choices.iter().enumerate() {
                    println!(
                        "  {}. {} — {}",
                        i + 1,
                        game.card_label(c),
                        game.data.cards[c].text
                    );
                }
                prompt("Pick a card")
            }
            Phase::FinalExam(exam) => {
                println!(
                    "The Jury (resolve {}, patience {}) asks:",
                    exam.resolve, exam.patience
                );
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
            "t" | "transit" => {
                let mode = if game.travel_mode == ht_core::data::TravelMode::Walk {
                    ht_core::data::TravelMode::Transit
                } else {
                    ht_core::data::TravelMode::Walk
                };
                if let Err(e) = game.set_travel_mode(mode) {
                    println!("✗ {e}");
                } else {
                    println!("Travel mode: {:?}", mode);
                }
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
                "r" | "roll" => game.roll_bus().map_err(String::from),
                s => number(s)
                    .ok_or_else(|| "Type 'r' or a card number.".to_string())
                    .and_then(|i| game.play_card(i).map_err(String::from)),
            },
            Phase::Move { .. } => {
                let dests = game.destinations();
                match number(&input).and_then(|i| dests.get(i)) {
                    Some((n, _)) => {
                        let n = n.clone();
                        game.travel(&n).map_err(String::from)
                    }
                    None => Err("Pick a destination number.".into()),
                }
            }
            Phase::Node => number(&input)
                .ok_or_else(|| "Pick an option number.".to_string())
                .and_then(|i| game.choose_option(i).map_err(String::from)),
            Phase::Encounter(_) => match input.as_str() {
                "p" | "pass" => game.encounter_pass().map_err(String::from),
                "f" | "flee" => game.encounter_flee().map_err(String::from),
                s => {
                    let nums: Option<Vec<usize>> = s.split_whitespace().map(number).collect();
                    match nums.as_deref() {
                        Some([card, mods @ ..]) => game.encounter_play(*card, mods).map_err(String::from),
                        _ => Err("Type a card number (and modifiers), 'p' or 'f'.".into()),
                    }
                }
            },
            Phase::Draft { .. } => number(&input)
                .ok_or_else(|| "Pick a number.".to_string())
                .and_then(|i| game.choose_draft(i).map_err(String::from)),
            Phase::FinalExam(_) => number(&input)
                .ok_or_else(|| "Pick a number.".to_string())
                .and_then(|i| game.exam_answer(i).map_err(String::from)),
            Phase::GameOver { .. } => return,
        };
        if let Err(e) = result {
            println!("✗ {e}");
        }
    }
}
