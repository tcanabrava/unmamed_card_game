//! Read-only questions front-ends ask the game.

use super::*;

impl Game {
    pub fn drain_log(&mut self) -> Vec<String> {
        std::mem::take(&mut self.log)
            .into_iter()
            .map(|m| m.english())
            .collect()
    }

    pub fn drain_messages(&mut self) -> Vec<crate::message::Message> {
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

    /// Each round takes place in daylight or after dark, starting in daylight.
    /// Derived from the round so loading a save restores the same time.
    pub fn is_night(&self) -> bool {
        self.round.max(1).is_multiple_of(2)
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

    pub fn objective_message(&self) -> Message {
        let parts = crate::message::text_list(self.map().objective.iter().map(|o| match o {
            Objective::Ects { at_least } => message("objective-ects").arg("count", *at_least),
            Objective::Grades { at_least } => message("objective-grades").arg("count", *at_least),
            Objective::Money { at_least } => message("objective-money").arg("count", *at_least),
            Objective::Housing { at_least } => {
                let tiers = &self.data.config.housing;
                let name = tiers
                    .iter()
                    .find(|t| t.id == *at_least)
                    .map_or(at_least, |t| &t.name);
                message("objective-housing")
                    .arg("housing", content("housing", at_least, "name", name))
            }
        }));
        message("objective-go").arg("requirements", parts).arg(
            "place",
            content(
                "place",
                &self.map().exit,
                "name",
                self.node_name(&self.map().exit),
            ),
        )
    }
    pub fn objective_text(&self) -> String {
        self.objective_message().english()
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
            return Err(message("core-travel-mode-error-before-travelling"));
        }
        if mode == TravelMode::Transit && !self.map().has_transit() {
            return Err(message("core-travel-mode-error-no-transit"));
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
    pub fn journey_message(&self, to: &str) -> Message {
        if self.travel_mode == TravelMode::Transit
            && let Some(j) = self.map().transit_journey(&self.position, to)
        {
            return message("journey-transit")
                .arg("walk", j.walk_m)
                .arg("ride", j.ride_m)
                .arg("boardings", j.boardings);
        }
        self.map().distance_metres(&self.position, to).map_or_else(
            || message("journey-walk"),
            |m| message("journey-walk-metres").arg("metres", m),
        )
    }
    pub fn journey_description(&self, to: &str) -> String {
        self.journey_message(to).english()
    }

    /// Rent and the part of the debt collected on a rent day in `season`, from
    /// this much money. Rent comes first: debt alone never costs the student
    /// their last euro, and with it their home.
    pub fn rent_day(&self, season: &Season, money: i32) -> (i32, i32) {
        let rent = (self.student.rent as f32 * season.rent_multiplier).round() as i32;
        let instalment = self.data.stores.as_ref().map_or(0, |s| s.debt_instalment);
        let spare = (money - rent - 1).max(0);
        (rent, self.student.debt.min(instalment).min(spare))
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
            for (i, a) in self.data.node_types[&node.kind].actions_on(self.round) {
                let cost = self.scaled_cost(a.cost);
                let label = if cost > 0 {
                    message("action-cost")
                        .arg(
                            "action",
                            content("action", &format!("{}-{i}", node.kind), "label", &a.label),
                        )
                        .arg("cost", cost)
                        .english()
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
        if !blocked && let Some(kind) = self.store_at(&self.position) {
            v.push(NodeOption {
                label: message(match kind {
                    StoreKind::Bookshop => "action-bookshop",
                    StoreKind::Recycling => "action-recycling",
                })
                .arg("cost", self.store_price_from(&self.position))
                .english(),
                kind: NodeOptionKind::Store,
                available: true,
            });
        }
        if !blocked {
            for (i, price) in self.garments_at(&self.position) {
                v.push(NodeOption {
                    label: self.garment_label(i, price).english(),
                    kind: NodeOptionKind::Garment(i),
                    available: self.student.money > price,
                });
            }
        }
        // Emergencies stay open whatever the law of the day says.
        if let Some(price) = self.hospital_price(&self.position) {
            v.push(NodeOption {
                label: message("action-hospital").arg("cost", price).english(),
                kind: NodeOptionKind::Hospital,
                available: self.student.injury > 0 && self.student.money >= price,
            });
        }
        if self.student.home.as_deref() == Some(self.position.as_str()) {
            v.push(NodeOption {
                label: message("action-rest").english(),
                kind: NodeOptionKind::Rest,
                available: true,
            });
        }
        if self.position == self.map().exit {
            let met = self.objective_met();
            let label = if met {
                self.exit_label().english()
            } else {
                message("action-exit-locked")
                    .arg("objective", self.objective_message())
                    .english()
            };
            v.push(NodeOption {
                label,
                kind: NodeOptionKind::Exit,
                available: met,
            });
        }
        if self.student.depressed && !self.student.called_home {
            v.push(NodeOption {
                label: self.call_home_label().english(),
                kind: NodeOptionKind::CallHome,
                available: true,
            });
        }
        v.push(NodeOption {
            label: message("core-do-nothing").english(),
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
        let label = message("discourse-card-label")
            .arg("name", content("card", id, "name", &c.name))
            .arg(
                "kind",
                message(match c.battle.kind {
                    ht_battle::CardKind::CashIn => "discourse-kind-cash",
                    ht_battle::CardKind::DoubleStrike => "discourse-kind-double",
                    ht_battle::CardKind::Attack => "discourse-kind-attack",
                    ht_battle::CardKind::Expose => "discourse-kind-expose",
                    ht_battle::CardKind::Defense => "discourse-kind-defense",
                    ht_battle::CardKind::PowerTrip => "discourse-kind-power-trip",
                    ht_battle::CardKind::WebSearch => "discourse-kind-web-search",
                }),
            )
            .arg("power", c.battle.power)
            .english();
        match crate::message::battle_twist(c.battle.twist) {
            Some((_, rule)) => format!("{label} · {}", rule.english()),
            None => label,
        }
    }

    /// What the student starts the next battle with.
    pub fn health(&self) -> i32 {
        self.data.config.battle_composure - self.student.injury
    }

    /// What a hospital at `node` asks for treating everything today.
    pub fn hospital_price(&self, node: &str) -> Option<i32> {
        let rules = self.data.injuries.as_ref()?;
        let here = rules.hospitals.iter().any(|id| id == node);
        here.then(|| self.scaled_cost(rules.price))
    }

    pub fn garment_label(&self, index: usize, price: i32) -> Message {
        let garment = &self.data.garments.as_ref().expect("offered").garments[index];
        message("action-garment")
            .arg("name", content("garment", &garment.id, "name", &garment.name))
            .arg("cost", price)
    }

    /// The boss waiting at the exit, once there is a reason to go there.
    pub fn waiting_boss(&self) -> Option<&Boss> {
        self.data
            .boss(self.map_index)
            .filter(|_| self.objective_met())
    }

    /// What leaving the chapter takes, for an exit that is open.
    pub fn exit_label(&self) -> Message {
        match self.waiting_boss() {
            Some(boss) => message("action-face-boss").arg("name", self.boss_name(boss)),
            None => message("action-next-chapter"),
        }
    }

    pub fn boss_name(&self, boss: &Boss) -> Message {
        content("enemy", &boss.enemy, "name", &self.data.enemies[&boss.enemy].name)
    }

    pub fn call_home_label(&self) -> Message {
        message("action-call-home").arg("amount", self.data.config.depression_recover)
    }

    pub fn burnout_warning(&self) -> Option<Message> {
        let cfg = &self.data.config;
        self.student.depressed.then(|| {
            message("hud-burnout")
                .arg(
                    "rounds",
                    cfg.burnout_rounds
                        .saturating_sub(self.student.depressed_rounds),
                )
                .arg("target", cfg.depression_recover)
        })
    }

    pub fn status(&self) -> String {
        let s = &self.student;
        message("core-status")
            .arg("round", self.round)
            .arg("deadline", self.data.config.deadline_rounds)
            .arg(
                "season",
                content("season", &self.season().id, "name", &self.season().name),
            )
            .arg("money", s.money)
            .arg(
                "debt",
                match s.debt {
                    0 => Message::default(),
                    debt => message("core-status-debt").arg("debt", debt),
                },
            )
            .arg("grades", s.grades)
            .arg("social", s.social)
            .arg(
                "injury",
                match s.injury {
                    0 => Message::default(),
                    _ => message("core-status-injury")
                        .arg("health", self.health())
                        .arg("full", self.data.config.battle_composure),
                },
            )
            .arg("ects", s.ects)
            .arg(
                "housing",
                content("housing", &self.housing().id, "name", &self.housing().name),
            )
            .arg(
                "home",
                s.home.as_ref().map_or_else(Message::default, |id| {
                    message("core-status-home")
                        .arg("place", content("place", id, "name", self.node_name(id)))
                }),
            )
            .arg("condition", self.burnout_warning().unwrap_or_default())
            .english()
    }
}
