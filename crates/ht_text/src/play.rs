//! The interactive loop: show the current phase, read a command, act.

use crate::view::*;
use ht_core::data::StoreKind;
use ht_core::game::{Game, Phase};
use std::io::{self, BufRead, Write};

/// The stock of a bookshop, or the cards that could be thrown away.
fn store_cards(game: &Game) -> Vec<String> {
    match game.store_at(&game.position) {
        Some(StoreKind::Bookshop) => game.store_stock(&game.position),
        _ => game.owned_cards(),
    }
}

fn rarity(game: &Game, card: &str) -> String {
    ht_core::message::msg(game.data.cards[card].rarity.label()).english()
}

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
            Phase::Store => {
                let from = game.store_price_from(&game.position);
                let (title, price) = match game.store_at(&game.position) {
                    Some(StoreKind::Bookshop) => ("Buy a card, from", from),
                    _ => ("Remove a card for good, for", from),
                };
                println!(
                    "{title} €{price} · You have €{} · Deals left this round: {}",
                    game.student.money,
                    game.deals_left()
                );
                for (i, c) in store_cards(game).iter().enumerate() {
                    let price = match game.store_at(&game.position) {
                        Some(kind @ StoreKind::Bookshop) => {
                            format!("  €{}", game.store_price(kind, c))
                        }
                        _ => String::new(),
                    };
                    println!(
                        "  {:>2}. {} [{}]{price} — {}",
                        i + 1,
                        game.card_label(c),
                        rarity(game, c),
                        game.data.cards[c].text
                    );
                }
                prompt("Card number, [l]eave")
            }
            Phase::Encounter(enc) => {
                let enemy = &game.data.enemies[&enc.enemy];
                println!(
                    "{} — enemy composure {}, your composure {}",
                    enemy.name, enc.resolve, enc.patience
                );
                println!(
                    "Round {} · {} card plays left · opening locked: {}",
                    enc.round, enc.cards_left, enc.opening_locked
                );
                let m = &enc.player_state;
                println!(
                    "Files {} · Allies {} · Weak next round {} · Held cards {}",
                    m.files,
                    m.allies,
                    m.debt,
                    enc.locked_slots()
                );
                if let Some(perk) = ht_core::message::battle_tactic(
                    enc,
                    enc.enemy_plan
                        .iter()
                        .any(|id| game.data.enemy_cards[id].battle.kind.is_attack()),
                ) {
                    println!("{}", perk.english());
                }
                for hint in ht_core::message::battle_pressure(
                    enc,
                    enc.enemy_plan
                        .iter()
                        .any(|id| game.data.enemy_cards[id].battle.kind.is_attack()),
                ) {
                    println!("{}", hint.english());
                }
                let plan = enc
                    .enemy_plan
                    .iter()
                    .map(|id| game.data.enemy_cards[id].battle);
                for (id, result) in enc.enemy_plan.iter().zip(enc.forecast(plan)) {
                    let c = &game.data.enemy_cards[id];
                    println!(
                        "Incoming: {} · {}",
                        c.name,
                        ht_core::message::battle_effect(c.battle.kind, &result).english()
                    );
                }
                if let (Some(other), Some(table)) = (&enc.fight.partner, &enc.partner) {
                    let plan: Vec<_> = table
                        .plan
                        .iter()
                        .map(|id| game.data.enemy_cards[id].name.as_str())
                        .collect();
                    println!(
                        "Also here: {} — composure {}, shield {} · Incoming: {} · [a]im at them",
                        game.data.enemies[&other.enemy].name,
                        other.resolve,
                        other.state.shield,
                        plan.join(", ")
                    );
                }
                println!("{}", game.status());
                show_hand(game);
                println!(
                    "Shield {} · bonus +{} · next hit +{} · weakened by {} · incoming {} after shield",
                    enc.player_state.shield,
                    enc.player_state.power + enc.player_state.temporary,
                    enc.player_state.combo,
                    enc.player_state.weak,
                    enc.incoming_damage(
                        enc.enemy_plan
                            .iter()
                            .map(|id| game.data.enemy_cards[id].battle)
                    )
                );
                println!(
                    "Guard adds 1 and Expose adds 2 to your next hit this turn. Expose also weakens their next attack."
                );
                prompt(if enc.opening_locked {
                    "Card number, [p] end turn, [f]lee"
                } else {
                    println!("{}", ht_core::message::msg("battle-d4-odds").english());
                    "Card number, [r] Risk D4 (1–4), [p] end turn, [f]lee"
                })
            }
            Phase::Draft { choices } => {
                for (i, c) in choices.iter().enumerate() {
                    println!(
                        "  {}. {} [{}] — {}{}",
                        i + 1,
                        game.card_label(c),
                        rarity(game, c),
                        game.data.cards[c].text,
                        if game.deck_style.synergy(game.data.cards[c].battle) {
                            format!("  [{}]", game.deck_style.name().english())
                        } else {
                            String::new()
                        }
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
                "r" | "roll" => game.encounter_roll().map_err(String::from),
                "p" | "pass" => game.encounter_pass().map_err(String::from),
                "f" | "flee" => game.encounter_flee().map_err(String::from),
                "a" | "aim" => game.encounter_aim().map_err(String::from),
                s => {
                    let nums: Option<Vec<usize>> = s.split_whitespace().map(number).collect();
                    match nums.as_deref() {
                        Some([card, mods @ ..]) => {
                            game.encounter_play(*card, mods).map_err(String::from)
                        }
                        _ => Err("Type 'r', a card number, 'p' or 'f'.".into()),
                    }
                }
            },
            Phase::Store if matches!(input.as_str(), "l" | "leave") => {
                game.store_leave().map_err(String::from)
            }
            Phase::Store => {
                let cards = store_cards(game);
                match number(&input).filter(|i| *i < cards.len()) {
                    Some(i) if game.store_at(&game.position) == Some(StoreKind::Bookshop) => {
                        game.store_buy(i).map_err(String::from)
                    }
                    Some(i) => game.store_remove(&cards[i]).map_err(String::from),
                    None => Err("Type a card number or 'l'.".into()),
                }
            }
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
