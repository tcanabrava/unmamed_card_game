use ht_core::GameData;
use ht_core::assets::{find_assets, time_seed};
use ht_core::message::content;
use std::io;
use std::path::Path;
use std::process::ExitCode;
use std::sync::Arc;

// Routes borrows three campaign decks for different speakers. Use the same
// wording in the terminal, the forecast, the log and the animated reply.
fn route_dialogue(data: &mut GameData) {
    for card in data.enemy_cards.values_mut() {
        card.name = content("route-intent", &card.id, "name", &card.name).english();
        card.text = content("route-intent", &card.id, "text", &card.text).english();
    }
}

fn main() -> ExitCode {
    let usage = "Usage: hostile_takeover_routes [--seed NUMBER] [--course liberal-arts|law|computer-science|social-work] [--text]";
    let mut args = std::env::args().skip(1);
    let mut seed = None;
    let mut style = ht_core::game::DeckStyle::Mixed;
    let mut text = !cfg!(feature = "gui");
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--help" | "-h" => {
                println!("{usage}");
                return ExitCode::SUCCESS;
            }
            "--text" => text = true,
            "--course" | "--deck" => {
                let Some(deck) = args.next().and_then(|id| id.parse().ok()) else {
                    eprintln!("{usage}");
                    return ExitCode::FAILURE;
                };
                style = deck;
            }
            "--seed" => {
                seed = args.next().and_then(|value| value.parse::<u64>().ok());
                if seed.is_none() {
                    eprintln!("--seed requires an unsigned integer.");
                    return ExitCode::FAILURE;
                }
            }
            _ => {
                eprintln!("{usage}");
                return ExitCode::FAILURE;
            }
        }
    }

    let seed = seed.unwrap_or_else(time_seed);
    let assets = find_assets(Path::new(env!("CARGO_MANIFEST_DIR")));
    let data = match GameData::load(assets.join("data")) {
        Ok(mut data) => {
            route_dialogue(&mut data);
            Arc::new(data)
        }
        Err(errors) => {
            for error in errors {
                eprintln!("{error}");
            }
            return ExitCode::FAILURE;
        }
    };
    #[cfg(feature = "gui")]
    if !text {
        return match ht_gui::run_routes(data, seed, &assets, style) {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("{error}");
                ExitCode::FAILURE
            }
        };
    }
    let _ = text;
    match ht_routes::play(data, seed, style) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) if error.kind() == io::ErrorKind::BrokenPipe => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ht_routes::Shelter;

    #[test]
    fn only_lodging_opponents_get_new_lines_in_routes() {
        let mut data = GameData::load(concat!(env!("CARGO_MANIFEST_DIR"), "/assets/data")).unwrap();
        let original = data.enemy_cards.clone();
        route_dialogue(&mut data);
        for (id, enemy) in &data.enemies {
            let lodging = [Shelter::Couch, Shelter::Hostel, Shelter::Hotel]
                .iter()
                .any(|bed| bed.opponent().unwrap().deck == id.as_str());
            for key in &enemy.deck {
                let card = &data.enemy_cards[key];
                assert_eq!(card.name != original[key].name, lodging, "{key}");
                assert_eq!(card.text != original[key].text, lodging, "{key}");
            }
        }
    }
}
