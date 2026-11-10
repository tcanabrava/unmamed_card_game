//! Printing the game state: hand, map, help.

use ht_core::data::CardKind;
use ht_core::game::{Game, Phase};

pub(crate) fn print_log(game: &mut Game) {
    for line in game.drain_log() {
        println!("{line}");
    }
}

pub(crate) fn show_hand(game: &Game) {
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

pub(crate) fn show_hand_long(game: &Game) {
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

pub(crate) fn markers(game: &Game, node: &str) -> String {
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

pub(crate) fn show_map(game: &Game) {
    let map = game.map();
    println!("{} — goal: {}", map.name, game.objective_text());
    for n in &map.nodes {
        let links: Vec<String> = map.neighbours(&n.id).iter().map(|x| game.node_name(x)).collect();
        println!("  {}{}\n      → {}", n.name, markers(game, &n.id), links.join(", "));
    }
}

pub(crate) fn print_help() {
    println!(
        "Each round: roll the bus (1d6 stops), travel, then act at the node.\n\
         Encounters: play an action card and roll a d20 against its difficulty.\n\
         Add up to 2 modifier cards to the roll. Cards that ★ counter the enemy's\n\
         intent get a bonus. Success blocks the intent; failure lets it hit you.\n\
         Commands anywhere: 'm' map, 'h' hand with details, 'help', 'q' quit."
    );
}
