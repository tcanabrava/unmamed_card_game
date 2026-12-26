//! The goal-directed bot: one sensible decision per call.

use super::fight;
use super::needs::Needs;
use super::shop;
use crate::data::CardKind;
use crate::game::{ActionResult, Game, NodeOptionKind, Phase};
use crate::rng::Rng;

/// Makes one decision. Returns false if the game is over.
pub fn smart_step(game: &mut Game, rng: &mut Rng) -> bool {
    let result = match &game.phase {
        Phase::GameOver { .. } => return false,
        Phase::Bus => bus(game),
        Phase::Move { .. } => travel(game, rng),
        Phase::Node => node(game),
        Phase::Store => shop::act(game),
        Phase::Encounter(_) => fight::act(game),
        Phase::Draft { .. } => draft(game),
        Phase::FinalExam(exam) => {
            // A decent memory: right three times out of four.
            let i = if rng.chance(75) {
                exam.correct
            } else {
                rng.below(exam.options.len())
            };
            game.exam_answer(i)
        }
    };
    if let Err(e) = result {
        panic!("smart bot made an illegal move in {:?}: {e}", game.phase);
    }
    true
}

/// Where to head: the exit once the goal is met, else the nearest node of
/// the most needed type (avoiding the police).
fn goal(game: &Game) -> Option<String> {
    let map = game.map();
    if let Some(id) = treatment(game) {
        return Some(id);
    }
    if game.objective_met() {
        return Some(map.exit.clone());
    }
    let needs = Needs::of(game);
    if !needs.urgent()
        && let Some(id) = shop::errand(game)
    {
        return Some(id);
    }
    let dist = map.distances(&game.position);
    for kinds in [needs.wanted_node_types(), &["university"][..]] {
        let best = map
            .nodes
            .iter()
            .filter(|n| kinds.contains(&n.kind.as_str()) && n.id != game.police)
            .filter_map(|n| dist.get(&n.id).map(|d| (*d, n.id.clone())))
            .min();
        if let Some((_, id)) = best {
            return Some(id);
        }
    }
    None
}

/// What one point of missing health is worth.
const HEAL_VALUE: f32 = 2.0;
/// A detour to the hospital starts at this injury, and is at most this long.
const BADLY_HURT: i32 = 2;
const DETOUR: u32 = 3;

/// Where a badly hurt student gets help without a long trip.
fn treatment(game: &Game) -> Option<String> {
    if game.student.injury < BADLY_HURT {
        return None;
    }
    // Not with the rent money.
    let (rent, debt) = game.rent_day(game.season(), game.student.money);
    let spare = rent + debt;
    let dist = game.map().distances(&game.position);
    let pays = |id: &str| {
        game.hospital_price(id)
            .is_some_and(|price| game.student.money - price >= spare)
    };
    game.map()
        .nodes
        .iter()
        .filter(|n| n.id != game.police && pays(&n.id))
        .filter_map(|n| Some((*dist.get(&n.id)?, n.id.clone())))
        .filter(|(d, _)| *d <= DETOUR)
        .min()
        .map(|(_, id)| id)
}

fn bus(game: &mut Game) -> ActionResult {
    let needs = Needs::of(game);
    let data = game.data.clone();
    let far = goal(game)
        .and_then(|g| game.map().distances(&game.position).get(&g).copied())
        .unwrap_or(0)
        > 5;
    for (i, id) in game.hand.iter().enumerate() {
        let c = &data.cards[id];
        let useful_help = c.kind == CardKind::Help
            && c.good
                .as_ref()
                .is_some_and(|g| needs.value(game, &g.effects) > 1.0);
        let useful_bus =
            c.kind == CardKind::Modifier && c.bus_bonus != 0 && c.roll_bonus == 0 && far;
        if useful_help || useful_bus {
            return game.play_card(i);
        }
    }
    game.roll_bus()
}

fn travel(game: &mut Game, rng: &mut Rng) -> ActionResult {
    let dests = game.destinations();
    let target = match goal(game) {
        Some(g) => {
            let to_goal = game.map().distances(&g);
            let best = dests
                .iter()
                .filter_map(|(d, _)| to_goal.get(d).map(|x| (*x, d.clone())))
                .min();
            best.map(|(_, d)| d)
        }
        None => None,
    };
    let target = target.unwrap_or_else(|| {
        rng.pick(&dests)
            .expect("current node is reachable")
            .0
            .clone()
    });
    game.travel(&target)
}

/// Scores every option against current needs and takes the best.
fn node(game: &mut Game) -> ActionResult {
    let needs = Needs::of(game);
    let data = game.data.clone();
    let kind = game
        .map()
        .node(&game.position)
        .map(|n| n.kind.clone())
        .unwrap_or_default();
    let options = game.node_options();
    let mut best = (0.0f32, None);
    for (i, o) in options.iter().enumerate() {
        if !o.available {
            continue;
        }
        let score = match o.kind {
            NodeOptionKind::Exit => 1000.0,
            NodeOptionKind::CallHome => 100.0,
            NodeOptionKind::Leave => 0.0,
            NodeOptionKind::Store if game.deals_left() > 0 && shop::deal(game, &game.position).is_some() => 50.0,
            NodeOptionKind::Store => -1.0,
            // It leaves the turn free, so go before anything else.
            NodeOptionKind::Hospital => 60.0,
            NodeOptionKind::Garment(g) if shop::outfit(game, &game.position) == Some(g) => 55.0,
            NodeOptionKind::Garment(_) => -1.0,
            NodeOptionKind::Rest => {
                let sleep = data.injuries.as_ref().map_or(0, |i| i.sleep);
                let healed = sleep.min(game.student.injury) as f32;
                0.8 + HEAL_VALUE * healed + data.config.rest_social as f32 * needs.social
            }
            NodeOptionKind::Action(a) => {
                let action = &data.node_types[&kind].actions[a];
                let cost = game.scaled_cost(action.cost) as f32 * needs.money;
                let direct = needs.value(game, &action.effects);
                let fight = action.encounter.as_ref().map_or(0.0, |e| {
                    let enemy = &data.enemies[e];
                    // Roughly a coin flip against most enemies.
                    0.5 * (needs.value(game, &enemy.win) + needs.value(game, &action.on_win))
                        + 0.5 * needs.value(game, &enemy.lose)
                });
                direct + fight - cost
            }
        };
        if score > best.0 {
            best = (score, Some(i));
        }
    }
    let choice = best.1.unwrap_or_else(|| {
        options
            .iter()
            .position(|o| o.kind == NodeOptionKind::Leave)
            .unwrap_or(0)
    });
    game.choose_option(choice)
}

/// Prefer strong discourse cards while still valuing utility.
fn draft(game: &mut Game) -> ActionResult {
    let Phase::Draft { choices } = &game.phase else {
        return Err("no draft".into());
    };
    let data = game.data.clone();
    let score = |id: &String| shop::strength(&data.cards[id]);
    let best = (0..choices.len())
        .max_by(|a, b| score(&choices[*a]).total_cmp(&score(&choices[*b])))
        .unwrap_or(0);
    game.choose_draft(best)
}
