//! Reproducible starting-deck practice matches without campaign rewards.
#[path = "battle_balance/greedy.rs"]
mod greedy;

use ht_core::{
    Game, GameData, Phase,
    bot::fight as planner,
    data::BattleSeason,
    game::{DeckStyle, EncounterResult},
    rng::Rng,
};
use std::{process::ExitCode, sync::Arc};

const USAGE: &str = "Usage: battle_balance [DEALS] [COURSE|--compare] [--season SEASON]
       battle_balance [DEALS] --seasons
       battle_balance [DEALS] --cards [--season SEASON]
       battle_balance --replay ENEMY COURSE SEED [--roll|--setup] [--season SEASON]";

#[derive(Clone, Copy)]
enum Strategy {
    Greedy,
    Plan,
    Setup,
    Roll,
}

#[derive(Debug, PartialEq)]
struct Outcome {
    won: bool,
    rounds: u32,
    face: Option<u32>,
}

fn play(mut game: Game, strategy: Strategy, trace: bool) -> Outcome {
    let face = if matches!(strategy, Strategy::Roll) {
        game.encounter_roll().unwrap();
        Some(game.dice_roll.as_ref().unwrap().value)
    } else {
        None
    };
    let mut rounds = 0;
    while let Phase::Encounter(enc) = &game.phase {
        rounds = enc.round;
        assert!(
            rounds < 100,
            "stalled against {} on seed {}",
            enc.enemy,
            game.seed
        );
        if matches!(strategy, Strategy::Greedy) {
            greedy::act(&mut game).unwrap();
            continue;
        }
        let hand: Vec<_> = game
            .hand
            .iter()
            .map(|id| game.data.cards[id].battle)
            .collect();
        let reply: Vec<_> = enc
            .enemy_plan
            .iter()
            .map(|id| game.data.enemy_cards[id].battle)
            .collect();
        let order = planner::choose(enc, &hand, &reply, matches!(strategy, Strategy::Setup));
        if trace {
            let slots: Vec<_> = order.iter().map(|i| i + 1).collect();
            println!(
                "Round {rounds} · {} HP vs {} · {} actions · Shift {slots:?}",
                enc.patience, enc.resolve, enc.cards_left
            );
        }
        for step in 0..order.len() {
            let slot = planner::live_index(&order, step);
            if trace {
                println!(
                    "  {} + Enter   {}",
                    slot + 1,
                    game.data.cards[&game.hand[slot]].name
                );
            }
            game.encounter_play(slot, &[]).unwrap();
        }
        if let Phase::Encounter(enc) = &game.phase {
            if trace {
                println!(
                    "  P           Pass · {} incoming",
                    enc.incoming_damage(reply)
                );
            }
            game.encounter_pass().unwrap();
        }
    }
    let won = match game.drain_battle_feedback().last().and_then(|e| e.result) {
        Some(EncounterResult::Won) => true,
        Some(EncounterResult::Lost) => false,
        _ => panic!("missing practice outcome on seed {}", game.seed),
    };
    Outcome { won, rounds, face }
}

#[derive(Default)]
struct Tally {
    games: u64,
    wins: u64,
    rounds: u64,
}

impl Tally {
    fn record(&mut self, result: &Outcome) {
        self.games += 1;
        self.wins += u64::from(result.won);
        self.rounds += u64::from(result.rounds);
    }

    fn rate(&self) -> String {
        if self.games == 0 {
            return "—".into();
        }
        format!("{:.1}%", 100. * self.wins as f64 / self.games as f64)
    }
}

fn seasons(data: &Arc<GameData>, count: u64) -> Result<(), String> {
    println!("Setup strategy · {count} deals per opponent · starting decks with chapter perks");
    println!(
        "{:<10} {:<18} {:>9} {:>10} {:>9}",
        "Season", "Course", "Regular", "Supervisor", "Rounds"
    );
    for season in BattleSeason::ALL {
        for style in DeckStyle::ALL {
            let mut regular = Tally::default();
            let mut boss = Tally::default();
            for (id, enemy) in &data.enemies {
                let tally = if enemy.passive == ht_battle::Passive::Review {
                    &mut boss
                } else {
                    &mut regular
                };
                for seed in 0..count {
                    let game = Game::practice_in_season(data.clone(), seed, id, style, season)?;
                    tally.record(&play(game, Strategy::Setup, false));
                }
            }
            println!(
                "{:<10} {:<18} {:>9} {:>10} {:>9.2}",
                season.id(),
                style.course(),
                regular.rate(),
                boss.rate(),
                regular.rounds as f64 / regular.games.max(1) as f64
            );
        }
    }
    Ok(())
}

fn compare(data: &Arc<GameData>, count: u64, season: BattleSeason) -> Result<(), String> {
    println!("Wins across {count} matched deals per opponent and course");
    println!(
        "Greedy scores cards individually. Plan rehearses turns. Setup also values future power."
    );
    println!(
        "D4 rolls before using Plan. Rounds is the Plan average. Replay is the first seed Plan won and Greedy lost.\n"
    );
    for style in DeckStyle::ALL {
        println!("{}", style.course());
        println!(
            "{:<24} {:>7} {:>7} {:>7} {:>7} {:>7} {:>7}",
            "Opponent", "Greedy", "Plan", "Setup", "D4", "Rounds", "Replay"
        );
        let mut total: [Tally; 4] = Default::default();
        let mut faces: [Tally; 4] = Default::default();
        for id in data.enemies.keys() {
            let mut row: [Tally; 4] = Default::default();
            let mut replay = None;
            for seed in 0..count {
                let game = Game::practice_in_season(data.clone(), seed, id, style, season)?;
                let bot = play(game.clone(), Strategy::Greedy, false);
                let plan = play(game.clone(), Strategy::Plan, false);
                let setup = play(game.clone(), Strategy::Setup, false);
                let roll = play(game, Strategy::Roll, false);
                if plan.won && !bot.won {
                    replay.get_or_insert(seed);
                }
                faces[roll.face.unwrap() as usize - 1].record(&roll);
                for (i, outcome) in [&bot, &plan, &setup, &roll].into_iter().enumerate() {
                    row[i].record(outcome);
                    total[i].record(outcome);
                }
            }
            print_row(id, &row, replay);
        }
        print_row("All opponents", &total, None);
        print!("D4 by face");
        for (i, face) in faces.iter().enumerate() {
            print!(
                "   {} → {} ({}/{})",
                i + 1,
                face.rate(),
                face.wins,
                face.games
            );
        }
        println!("\n");
    }
    Ok(())
}

/// The starting deck with three more copies of `extra`, dealt afresh.
fn with_extra(
    data: &Arc<GameData>,
    seed: u64,
    enemy: &str,
    season: BattleSeason,
    extra: Option<&str>,
) -> Result<Game, String> {
    let mut game =
        Game::practice_in_season(data.clone(), seed, enemy, DeckStyle::default(), season)?;
    let size = game.hand.len();
    let mut cards = game.owned_cards();
    cards.extend(extra.into_iter().flat_map(|id| vec![id.to_string(); 3]));
    Rng::new(seed ^ 0xca2d).shuffle(&mut cards);
    game.hand = cards.split_off(cards.len() - size);
    game.deck.draw = cards;
    game.deck.discard.clear();
    Ok(game)
}

/// What each card is worth: wins with three more copies in the starting deck.
fn cards(data: &Arc<GameData>, count: u64, season: BattleSeason) -> Result<(), String> {
    let tally = |extra: Option<&str>| -> Result<Tally, String> {
        let mut tally = Tally::default();
        for enemy in data.enemies.keys() {
            for seed in 0..count {
                let game = with_extra(data, seed, enemy, season, extra)?;
                tally.record(&play(game, Strategy::Setup, false));
            }
        }
        Ok(tally)
    };
    let ids: Vec<Option<&str>> = std::iter::once(None)
        .chain(data.cards.keys().map(|id| Some(id.as_str())))
        .collect();
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get().div_ceil(2));
    let mut rows = Vec::new();
    std::thread::scope(|scope| {
        let work: Vec<_> = ids
            .chunks(ids.len().div_ceil(threads))
            .map(|chunk| scope.spawn(|| chunk.iter().map(|id| Ok((*id, tally(*id)?))).collect()))
            .collect();
        for thread in work {
            let part: Result<Vec<_>, String> = thread.join().expect("no panic");
            rows.extend(part?);
        }
        Ok::<_, String>(())
    })?;
    rows.sort_by_key(|(_, tally)| std::cmp::Reverse(tally.wins));
    println!("{} · {count} matched deals per opponent", season.id());
    for (id, tally) in &rows {
        let battle = id.map(|id| data.cards[id].battle);
        println!(
            "{:<28} {:>7}  {}",
            id.unwrap_or("(starting deck)"),
            tally.rate(),
            battle.map_or(String::new(), |b| format!("{:?} {} {:?}", b.kind, b.power, b.twist))
        );
    }
    Ok(())
}

fn print_row(name: &str, row: &[Tally; 4], replay: Option<u64>) {
    let [bot, plan, setup, roll] = row;
    let seed = replay.map_or_else(|| "—".into(), |s| s.to_string());
    println!(
        "{name:<24} {:>7} {:>7} {:>7} {:>7} {:>7.2} {seed:>7}",
        bot.rate(),
        plan.rate(),
        setup.rate(),
        roll.rate(),
        plan.rounds as f64 / plan.games as f64
    );
}

fn run() -> Result<(), String> {
    let mut args: Vec<_> = std::env::args().skip(1).collect();
    let mut season = BattleSeason::Summer;
    let single = args.iter().position(|a| a == "--season");
    if let Some(i) = single {
        args.remove(i);
        season = args.get(i).ok_or(USAGE)?.parse()?;
        args.remove(i);
    }
    if matches!(args.first().map(String::as_str), Some("--help" | "-h")) {
        println!("{USAGE}");
        return Ok(());
    }
    let data = Arc::new(
        GameData::load(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/data"))
            .map_err(|errors| errors.join("\n"))?,
    );
    if let [mode, enemy, course, seed, rest @ ..] = args.as_slice()
        && mode == "--replay"
    {
        let strategy = match rest {
            [] => Strategy::Plan,
            [roll] if roll == "--roll" => Strategy::Roll,
            [setup] if setup == "--setup" => Strategy::Setup,
            _ => return Err(USAGE.into()),
        };
        let seed = seed
            .parse()
            .map_err(|_| "Seed must be an unsigned integer")?;
        let style: DeckStyle = course.parse()?;
        let game = Game::practice_in_season(data, seed, enemy, style, season)?;
        println!(
            "target/release/examples/mock_battle --enemy {enemy} --course {} --seed {seed} --season {}",
            style.course(),
            season.id()
        );

        if matches!(strategy, Strategy::Roll) {
            println!("Space to roll the opening D4, then continue.");
        }
        let outcome = play(game, strategy, true);
        println!("{}", if outcome.won { "Victory" } else { "Defeat" });
        return Ok(());
    }
    if matches!(args.as_slice(), [flag] if flag == "--compare" || flag == "--seasons" || flag == "--cards") {
        args.insert(0, "100".into());
    }
    if args.len() > 2 {
        return Err(USAGE.into());
    }
    let count = args
        .first()
        .map_or(Ok(100), |s| s.parse::<u64>())
        .ok()
        .filter(|&n| n > 0)
        .ok_or_else(|| format!("Deals must be a positive integer.\n{USAGE}"))?;
    if args.get(1).is_some_and(|s| s == "--cards") {
        return cards(&data, count, season);
    }
    if args.get(1).is_some_and(|s| s == "--compare") {
        return compare(&data, count, season);
    }
    if args.get(1).is_some_and(|s| s == "--seasons") {
        if single.is_some() {
            return Err(USAGE.into());
        }
        return seasons(&data, count);
    }
    let style = args
        .get(1)
        .map_or(Ok(DeckStyle::default()), |s| s.parse())?;
    println!("{:<24}  Wins/{count}   Mean rounds", "Opponent");
    for id in data.enemies.keys() {
        let mut tally = Tally::default();
        for seed in 0..count {
            let game = Game::practice_in_season(data.clone(), seed, id, style, season)?;
            tally.record(&play(game, Strategy::Setup, false));
        }
        println!(
            "{id:<24}  {:>5}      {:>5.2}",
            tally.wins,
            tally.rounds as f64 / count as f64
        );
    }
    Ok(())
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replay_uses_the_practice_deal_and_the_real_opening_roll() {
        let data = Arc::new(
            GameData::load(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/data")).unwrap(),
        );
        let mut faces = [false; 4];
        for seed in 0..32 {
            let game = Game::practice_battle(data.clone(), seed, "police").unwrap();
            let original_hand = game.hand.clone();
            let kept = play(game.clone(), Strategy::Plan, false);
            let rolled = play(game.clone(), Strategy::Roll, false);
            assert_eq!(kept.face, None);
            assert_eq!(play(game.clone(), Strategy::Plan, false), kept);
            let mut practice = game;
            practice.encounter_roll().unwrap();
            let Phase::Encounter(enc) = &practice.phase else {
                unreachable!()
            };
            assert_eq!(practice.hand, original_hand);
            assert_eq!(rolled.face, Some(enc.cards_left));
            faces[enc.cards_left as usize - 1] = true;
        }
        assert_eq!(faces, [true; 4]);
    }
}
