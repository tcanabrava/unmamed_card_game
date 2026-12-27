//! Printing the game state: hand, map, help.

use ht_core::data::{CardKind, StoreKind};
use ht_core::game::{Game, Phase};

pub(crate) fn print_log(game: &mut Game) {
    for line in game.drain_log() {
        println!("{line}");
    }
}

pub(crate) fn show_hand(game: &Game) {
    println!("Hand ({}/{}):", game.hand.len(), game.data.config.hand_max);
    for (i, id) in game.hand.iter().enumerate() {
        println!("  {:>2}. {}", i + 1, game.card_label(id));
    }
}

pub(crate) fn show_hand_long(game: &Game) {
    for (i, id) in game.hand.iter().enumerate() {
        let c = &game.data.cards[id];
        println!("  {:>2}. {} — {}", i + 1, game.card_label(id), c.text);
        if !matches!(game.phase, Phase::Encounter(_)) && c.kind != CardKind::Modifier {
            if let Some(g) = &c.good {
                println!("        If played before moving: {}", g.text);
            }
            if let Some(b) = &c.bad {
                println!("        On failure: {}", b.text);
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
        if let Some(boss) = game.waiting_boss() {
            m.push(format!("BOSS: {}", game.data.enemies[&boss.enemy].name));
        }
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
    if game.hospital_price(node).is_some() {
        m.push("hospital".into());
    }
    if !game.garments_at(node).is_empty() {
        m.push("clothes".into());
    }
    match game.store_at(node) {
        Some(StoreKind::Bookshop) => m.push("buy cards".into()),
        Some(StoreKind::Recycling) => m.push("remove cards".into()),
        None => {}
    }
    if m.is_empty() {
        String::new()
    } else {
        format!("  [{}]", m.join(", "))
    }
}

pub(crate) fn show_map(game: &Game) {
    let map = game.map();
    println!("{} — goal: {}", map.name, game.objective_text());
    for n in &map.nodes {
        let links: Vec<String> = map
            .neighbours(&n.id)
            .iter()
            .map(|x| game.node_name(x))
            .collect();
        println!(
            "  {}{}\n      → {}",
            n.name,
            markers(game, &n.id),
            links.join(", ")
        );
    }
}

pub(crate) fn print_help() {
    println!(
        "Roll a d6 for movement, pick a stop, then choose what to do there.\n\
         In a fight, each card costs one action. Start with three or press 'r' before your first card to roll for 1–4 instead.\n\
         Guard adds shield and +1 to your next hit this turn. Expose weakens their next hit and adds +2 to yours this turn.\n\
         Cash In spends all shield as damage. Double Strike applies Rush and Grit twice.\n\
         Grit adds attack power each future round. Rush boosts all hits this turn.\n\
         Check the incoming damage before you end your turn with 'p'.\n\
         Commands anywhere: 'm' map, 'h' hand with details, 'help', 'q' quit."
    );
}
