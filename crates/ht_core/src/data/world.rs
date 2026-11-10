//! The world: seasons, node types, maps and cities.

use serde::Deserialize;
use super::Effect;
use std::collections::{BTreeMap, VecDeque};


#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Periodic {
    pub every: u32,
    pub text: String,
    pub effects: Vec<Effect>,
}

#[derive(Debug, Clone, Deserialize)]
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

// ------------------------------------------------------------------ nodes --

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NodeAction {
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

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NodeType {
    pub id: String,
    pub name: String,
    pub actions: Vec<NodeAction>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MapNode {
    pub id: String,
    pub name: String,
    #[serde(rename = "type")]
    pub kind: String,
    /// Position on screen, for the Bevy map view.
    pub pos: [f32; 2],
    /// Enemy placed on this node when the map loads.
    #[serde(default)]
    pub enemy: Option<String>,
    /// Neighbourhood this node belongs to (for labels and grouping).
    #[serde(default)]
    pub district: Option<String>,
}

/// A neighbourhood label drawn on the map.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct District {
    pub id: String,
    pub name: String,
    pub pos: [f32; 2],
    /// Building style for the terrain: `old_town`, `urban`, `towers`,
    /// `suburb` or `village`.
    #[serde(default)]
    pub style: Option<String>,
}

/// A river drawn on the terrain, as a polyline in map coordinates.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct River {
    pub name: String,
    pub points: Vec<[f32; 2]>,
}

/// A round area on the terrain: `forest` or `park`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Area {
    pub kind: String,
    pub pos: [f32; 2],
    pub radius: f32,
}

/// How an edge is travelled. Purely visual for now: every edge is one step.
#[derive(Debug, Clone, Copy, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum EdgeKind {
    #[default]
    Walk,
    Bus,
    Tram,
    Train,
}

/// `["a", "b"]` or `["a", "b", "bus"]` in JSON.
#[derive(Debug, Clone, Deserialize)]
#[serde(try_from = "Vec<String>")]
pub struct Edge {
    pub a: String,
    pub b: String,
    pub kind: EdgeKind,
}

impl TryFrom<Vec<String>> for Edge {
    type Error = String;
    fn try_from(v: Vec<String>) -> Result<Self, String> {
        let kind = match v.get(2).map(String::as_str) {
            None | Some("walk") => EdgeKind::Walk,
            Some("bus") => EdgeKind::Bus,
            Some("tram") => EdgeKind::Tram,
            Some("train") => EdgeKind::Train,
            Some(other) => return Err(format!("unknown edge kind '{other}' (walk, bus, tram, train)")),
        };
        match v.len() {
            2 | 3 => Ok(Edge { a: v[0].clone(), b: v[1].clone(), kind }),
            _ => Err(format!("an edge is [a, b] or [a, b, kind], got {v:?}")),
        }
    }
}

/// A city graph shared by several season maps (`cities/<id>.json`).
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct City {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub districts: Vec<District>,
    #[serde(default)]
    pub rivers: Vec<River>,
    #[serde(default)]
    pub areas: Vec<Area>,
    pub nodes: Vec<MapNode>,
    pub edges: Vec<Edge>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Objective {
    Ects { at_least: i32 },
    Grades { at_least: i32 },
    Money { at_least: i32 },
    Housing { at_least: String },
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Map {
    pub id: String,
    pub name: String,
    pub intro: String,
    pub start: String,
    pub exit: String,
    pub police_start: String,
    pub politician_start: String,
    pub objective: Vec<Objective>,
    /// Use the nodes and edges of `cities/<city>.json`.
    #[serde(default)]
    pub city: Option<String>,
    /// Enemies placed on nodes when the map loads: node id -> enemy id.
    #[serde(default)]
    pub enemies: BTreeMap<String, String>,
    /// Own nodes/edges (if no `city`), or extra ones on top of the city.
    #[serde(default)]
    pub nodes: Vec<MapNode>,
    #[serde(default)]
    pub edges: Vec<Edge>,
    #[serde(default)]
    pub districts: Vec<District>,
    #[serde(default)]
    pub rivers: Vec<River>,
    #[serde(default)]
    pub areas: Vec<Area>,
    /// Built at load time from `edges`.
    #[serde(skip)]
    pub adjacency: BTreeMap<String, Vec<String>>,
    #[serde(skip)]
    index: BTreeMap<String, usize>,
    /// `adjacency` by node index, for fast path finding.
    #[serde(skip)]
    adj_index: Vec<Vec<usize>>,
}

impl Map {
    pub fn node(&self, id: &str) -> Option<&MapNode> {
        self.index.get(id).map(|i| &self.nodes[*i])
    }

    /// Merges the city (if any), places enemies and builds the lookup tables.
    pub(crate) fn build(&mut self, city: Option<City>) {
        if let Some(city) = city {
            let mut nodes = city.nodes;
            nodes.append(&mut self.nodes);
            self.nodes = nodes;
            let mut edges = city.edges;
            edges.append(&mut self.edges);
            self.edges = edges;
            let mut districts = city.districts;
            districts.append(&mut self.districts);
            self.districts = districts;
            let mut rivers = city.rivers;
            rivers.append(&mut self.rivers);
            self.rivers = rivers;
            let mut areas = city.areas;
            areas.append(&mut self.areas);
            self.areas = areas;
        }
        self.index = self.nodes.iter().enumerate().map(|(i, n)| (n.id.clone(), i)).collect();
        for (node, enemy) in &self.enemies {
            if let Some(&i) = self.index.get(node) {
                self.nodes[i].enemy = Some(enemy.clone());
            }
        }
        self.adjacency.clear();
        for e in &self.edges {
            self.adjacency.entry(e.a.clone()).or_default().push(e.b.clone());
            self.adjacency.entry(e.b.clone()).or_default().push(e.a.clone());
        }
        for list in self.adjacency.values_mut() {
            list.sort();
            list.dedup();
        }
        self.adj_index = self
            .nodes
            .iter()
            .map(|n| self.neighbours(&n.id).iter().filter_map(|m| self.index.get(m).copied()).collect())
            .collect();
    }

    pub fn neighbours(&self, id: &str) -> &[String] {
        self.adjacency.get(id).map(Vec::as_slice).unwrap_or(&[])
    }

    /// Shortest number of steps from `from` to every reachable node.
    pub fn distances(&self, from: &str) -> BTreeMap<String, u32> {
        let Some(&start) = self.index.get(from) else { return BTreeMap::new() };
        let mut dist = vec![u32::MAX; self.nodes.len()];
        let mut queue = VecDeque::from([start]);
        dist[start] = 0;
        while let Some(n) = queue.pop_front() {
            for &m in &self.adj_index[n] {
                if dist[m] == u32::MAX {
                    dist[m] = dist[n] + 1;
                    queue.push_back(m);
                }
            }
        }
        dist.iter()
            .enumerate()
            .filter(|(_, d)| **d != u32::MAX)
            .map(|(i, d)| (self.nodes[i].id.clone(), *d))
            .collect()
    }
}
