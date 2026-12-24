//! The world's rules content: seasons and what can be done at each kind of
//! node. The city graph itself (`Map`, `City`, `MapNode`...) is in `ht_map`.

use super::Effect;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

// `Map` below (one chapter) takes the place of `ht_map::Map` (its graph).
pub use ht_map::*;

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Periodic {
    pub every: u32,
    pub text: String,
    pub effects: Vec<Effect>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Season {
    pub id: String,
    pub name: String,
    pub text: String,
    #[serde(default)]
    pub bus_modifier: i32,
    #[serde(default = "one")]
    pub rent_multiplier: f32,
    #[serde(default = "one")]
    pub cost_multiplier: f32,
    #[serde(default)]
    pub periodic: Option<Periodic>,
}

fn one() -> f32 {
    1.0
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct NodeAction {
    /// Share another action's menu slot on a repeating timetable. The
    /// original runs first, then each alternate in declaration order.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rotates_with: Option<usize>,
    pub label: String,
    #[serde(default)]
    pub text: Option<String>,
    /// Money paid up front (scaled by the season's `cost_multiplier`).
    #[serde(default)]
    pub cost: i32,
    #[serde(default)]
    pub effects: Vec<Effect>,
    /// If set, the action starts an encounter against this enemy.
    #[serde(default)]
    pub encounter: Option<String>,
    /// Extra effects if that encounter is won.
    #[serde(default)]
    pub on_win: Vec<Effect>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct NodeType {
    pub id: String,
    pub name: String,
    pub actions: Vec<NodeAction>,
}

impl NodeType {
    /// Keep the authored index for localization, previews and execution.
    /// Viewing a menu never consumes RNG or advances the schedule.
    pub fn actions_on(&self, round: u32) -> impl Iterator<Item = (usize, &NodeAction)> {
        self.actions
            .iter()
            .enumerate()
            .filter(|(_, action)| action.rotates_with.is_none())
            .map(move |(slot, base)| {
                let alternatives = self
                    .actions
                    .iter()
                    .enumerate()
                    .filter(|(_, action)| action.rotates_with == Some(slot));
                let day = round.saturating_sub(1) as usize % (1 + alternatives.clone().count());
                std::iter::once((slot, base))
                    .chain(alternatives)
                    .nth(day)
                    .unwrap()
            })
    }
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Objective {
    Ects { at_least: i32 },
    Grades { at_least: i32 },
    Money { at_least: i32 },
    Housing { at_least: String },
}

/// One chapter (`maps/<id>.json`): a city graph plus where everyone starts
/// and what the student must achieve. Dereferences to the graph, so
/// `map.node(..)`, `map.nodes`, `map.distances(..)` work directly.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(from = "MapFile")]
pub struct Map {
    pub graph: ht_map::Map,
    pub intro: String,
    pub start: String,
    pub exit: String,
    pub police_start: String,
    pub politician_start: String,
    pub objective: Vec<Objective>,
    /// Use the nodes and edges of `cities/<city>.json`.
    pub city: Option<String>,
    /// Enemies placed on nodes when the map loads: node id -> enemy id.
    pub enemies: BTreeMap<String, String>,
}

impl std::ops::Deref for Map {
    type Target = ht_map::Map;
    fn deref(&self) -> &ht_map::Map {
        &self.graph
    }
}

impl std::ops::DerefMut for Map {
    fn deref_mut(&mut self) -> &mut ht_map::Map {
        &mut self.graph
    }
}

/// The JSON shape of a chapter file.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct MapFile {
    id: String,
    name: String,
    intro: String,
    start: String,
    exit: String,
    police_start: String,
    politician_start: String,
    objective: Vec<Objective>,
    #[serde(default)]
    city: Option<String>,
    #[serde(default)]
    enemies: BTreeMap<String, String>,
    /// Own nodes/edges (if no `city`), or extra ones on top of the city.
    #[serde(default)]
    nodes: Vec<MapNode>,
    #[serde(default)]
    edges: Vec<Edge>,
    #[serde(default)]
    districts: Vec<District>,
    #[serde(default)]
    rivers: Vec<River>,
    #[serde(default)]
    areas: Vec<Area>,
}

impl From<MapFile> for Map {
    fn from(file: MapFile) -> Self {
        Map {
            graph: ht_map::Map::from(City {
                navigation: None,
                id: file.id,
                name: file.name,
                districts: file.districts,
                rivers: file.rivers,
                areas: file.areas,
                nodes: file.nodes,
                edges: file.edges,
            }),
            intro: file.intro,
            start: file.start,
            exit: file.exit,
            police_start: file.police_start,
            politician_start: file.politician_start,
            objective: file.objective,
            city: file.city,
            enemies: file.enemies,
        }
    }
}
