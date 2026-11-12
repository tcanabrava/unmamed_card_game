//! Read-only questions front-ends ask the game.

use super::*;

impl Game {
    pub fn drain_log(&mut self) -> Vec<String> {
        std::mem::take(&mut self.log)
    }

    pub fn map(&self) -> &Map {
        &self.data.maps[self.map_index.min(self.data.maps.len() - 1)]
    }

    pub fn node_name(&self, id: &str) -> String {
        self.map()
            .node(id)
            .map(|n| n.name.clone())
            .unwrap_or_else(|| id.to_string())
    }

    pub fn season(&self) -> &Season {
        let len = self.data.config.season_length;
        let i = (self.round.max(1) - 1) / len;
        &self.data.seasons[(i as usize).min(self.data.seasons.len() - 1)]
    }

    pub fn housing(&self) -> &HousingTier {
        &self.data.config.housing[self.student.housing]
    }

    pub fn is_over(&self) -> bool {
        matches!(self.phase, Phase::GameOver { .. })
    }

    pub fn objective_met(&self) -> bool {
        let s = &self.student;
        self.map().objective.iter().all(|o| match o {
            Objective::Ects { at_least } => s.ects >= *at_least,
            Objective::Grades { at_least } => s.grades >= *at_least,
            Objective::Money { at_least } => s.money >= *at_least,
            Objective::Housing { at_least } => self
                .data
                .housing_index(at_least)
                .is_some_and(|i| s.housing >= i),
        })
    }

    pub fn objective_text(&self) -> String {
        let parts: Vec<String> = self
            .map()
            .objective
            .iter()
            .map(|o| match o {
                Objective::Ects { at_least } => format!("{at_least} ECTS"),
                Objective::Grades { at_least } => format!("grades {at_least}+"),
                Objective::Money { at_least } => format!("€{at_least}"),
                Objective::Housing { at_least } => {
                    let name = self
                        .data
                        .housing_index(at_least)
                        .map(|i| self.data.config.housing[i].name.clone())
                        .unwrap_or_default();
                    format!("housing: {name} or better")
                }
            })
            .collect();
        format!(
            "{}, then go to {}",
            parts.join(" + "),
            self.node_name(&self.map().exit)
        )
    }

    /// Nodes the student can travel to in the current `Move` phase.
    pub fn destinations(&self) -> Vec<(String, u32)> {
        let Phase::Move { steps } = self.phase else {
            return Vec::new();
        };
        let mut v: Vec<(String, u32)> = self
            .travel_distances()
            .into_iter()
            .filter(|(_, d)| *d <= steps)
            .collect();
        v.sort_by(|a, b| a.1.cmp(&b.1).then_with(|| a.0.cmp(&b.0)));
        v
    }

    pub fn set_travel_mode(&mut self, mode: TravelMode) -> ActionResult {
        if !matches!(self.phase, Phase::Bus | Phase::Move { .. }) {
            return Err("Choose travel mode before travelling.".into());
        }
        if mode == TravelMode::Transit && !self.map().has_transit() {
            return Err("No cached transit connections for this map.".into());
        }
        self.travel_mode = mode;
        Ok(())
    }
    pub fn travel_distances(&self) -> BTreeMap<String, u32> {
        let mut distances = self.map().distances(&self.position);
        if self.travel_mode == TravelMode::Transit
            && let Some(nav) = &self.map().navigation
            && let Some(transit) = &nav.transit
        {
            for j in &transit.journeys {
                if j.a == self.position {
                    distances.insert(j.b.clone(), j.effort_m.div_ceil(nav.metres_per_point));
                }
            }
        }
        distances
    }
    pub fn journey_description(&self, to: &str) -> String {
        if self.travel_mode == TravelMode::Transit
            && let Some(j) = self.map().transit_journey(&self.position, to)
        {
            return format!(
                "Walk {} m + ride {} m · {} boarding(s)",
                j.walk_m, j.ride_m, j.boardings
            );
        }
        self.map()
            .distance_metres(&self.position, to)
            .map_or("Walking route".into(), |m| {
                format!("{m} m walking along streets")
            })
    }

    pub fn scaled_cost(&self, cost: i32) -> i32 {
        (cost as f32 * self.season().cost_multiplier).round() as i32
    }

    pub fn node_options(&self) -> Vec<NodeOption> {
        let mut v = Vec::new();
        let Some(node) = self.map().node(&self.position) else {
            return v;
        };
        let blocked = self
            .laws
            .get(&self.position)
            .is_some_and(|l| self.data.laws[&l.law].blocks);
        if !blocked {
            for (i, a) in self.data.node_types[&node.kind].actions.iter().enumerate() {
                let cost = self.scaled_cost(a.cost);
                let label = if cost > 0 {
                    format!("{} (€{cost})", a.label)
                } else {
                    a.label.clone()
                };
                v.push(NodeOption {
                    label,
                    kind: NodeOptionKind::Action(i),
                    available: self.student.money >= cost,
                });
            }
        }
        if self.student.home.as_deref() == Some(self.position.as_str()) {
            v.push(NodeOption {
                label: "Rest at home".into(),
                kind: NodeOptionKind::Rest,
                available: true,
            });
        }
        if self.position == self.map().exit {
            let met = self.objective_met();
            let label = if met {
                "Leave for the next chapter".to_string()
            } else {
                format!(
                    "Leave for the next chapter (needs {})",
                    self.objective_text()
                )
            };
            v.push(NodeOption {
                label,
                kind: NodeOptionKind::Exit,
                available: met,
            });
        }
        v.push(NodeOption {
            label: "Do nothing".into(),
            kind: NodeOptionKind::Leave,
            available: true,
        });
        v
    }

    /// Short one-line description of a card for UIs.
    pub fn card_label(&self, id: &str) -> String {
        let Some(c) = self.data.cards.get(id) else {
            return id.to_string();
        };
        match c.kind {
            CardKind::Action => format!("{} [d20 ≥ {}]", c.name, c.difficulty),
            CardKind::Help => format!("{} [help]", c.name),
            CardKind::Modifier => {
                let mut parts = Vec::new();
                if c.roll_bonus != 0 {
                    parts.push(format!("roll {:+}", c.roll_bonus));
                }
                if c.bus_bonus != 0 {
                    parts.push(format!("bus {:+}", c.bus_bonus));
                }
                format!("{} [{}]", c.name, parts.join(", "))
            }
        }
    }

    pub fn status(&self) -> String {
        let s = &self.student;
        let home = s
            .home
            .as_deref()
            .map(|h| format!(" @ {}", self.node_name(h)))
            .unwrap_or_default();
        format!(
            "Round {}/{} · {} · €{} · Grades {}/20 · Social {}/10 · ECTS {} · {}{}{}",
            self.round,
            self.data.config.deadline_rounds,
            self.season().name,
            s.money,
            s.grades,
            s.social,
            s.ects,
            self.housing().name,
            home,
            if s.depressed { " · DEPRESSED" } else { "" },
        )
    }
}
