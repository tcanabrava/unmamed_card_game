//! Applying effects (money, grades, housing...) and eviction.

use super::*;

impl Game {
    /// A Help card can restore full movement before the very next bus roll.
    /// Only upkeep advances the burnout clock.
    pub(crate) fn update_social_condition(&mut self) {
        let s = &mut self.student;
        if s.social == 0 && !s.depressed {
            s.depressed = true;
            self.say(message(
                "core-effects-you-are-depressed-everything-takes-longer",
            ));
        } else if s.depressed && s.social >= self.data.config.depression_recover {
            s.depressed = false;
            s.depressed_rounds = 0;
            self.say(message(
                "core-turn-you-feel-a-bit-better-not-depressed-anymore",
            ));
        }
    }

    /// Losing a battle hurts until it is treated.
    pub(crate) fn hurt(&mut self) {
        let rules = self.data.wounds();
        let injury = (self.student.injury + rules.per_loss).min(rules.most);
        if injury > self.student.injury {
            self.student.injury = injury;
            self.say_health("core-injury-hurt");
        }
    }

    pub(crate) fn heal(&mut self, amount: i32) {
        if self.student.injury > 0 && amount > 0 {
            self.student.injury = (self.student.injury - amount).max(0);
            self.say_health("core-injury-healed");
        }
    }

    fn say_health(&mut self, key: &str) {
        let line = message(key)
            .arg("health", self.health())
            .arg("full", self.data.config.battle_composure);
        self.say(line);
    }

    pub(crate) fn evict(&mut self) {
        if self.student.housing == 0 {
            self.say(message(
                "core-effects-you-have-nothing-left-to-lose-literally",
            ));
            self.set_end(EndingCause::Broke);
            return;
        }
        let old = content("housing", &self.housing().id, "name", &self.housing().name);
        self.student.housing -= 1;
        self.student.rent = self.housing().rent;
        let pos = self.position.clone();
        self.student.home = self.find_home(self.student.housing, &pos);
        let new = content("housing", &self.housing().id, "name", &self.housing().name);
        self.say(
            message("core-effects-evicted-you-lose-your-new-home")
                .arg("old", &(old))
                .arg("new", &(new)),
        );
        let m = self.data.config.final_exam.eviction.clone();
        self.remember(m);
    }

    pub(crate) fn apply_effects(&mut self, effects: &[Effect], mut enc: Option<&mut Encounter>) {
        for e in effects {
            self.apply_effect(e, enc.as_deref_mut());
        }
    }

    pub(crate) fn apply_effect(&mut self, effect: &Effect, enc: Option<&mut Encounter>) {
        let cfg = &self.data.config;
        let s = &mut self.student;
        match effect {
            Effect::Money { amount } => {
                s.money += amount;
                let m = s.money;
                if *amount != 0 {
                    self.say(
                        message("core-effects-money")
                            .arg("amount", signed(amount))
                            .arg("v0", m.max(0)),
                    );
                }
                if *amount < 0 && m <= 0 {
                    self.student.money = 0;
                    if m < 0 && self.data.stores.is_some() {
                        self.student.debt -= m;
                        self.say(message("core-effects-debt").arg("debt", self.student.debt));
                    }
                    self.evict();
                }
            }
            Effect::Grades { amount } => {
                s.grades = (s.grades + amount).clamp(0, 20);
                let g = s.grades;
                let expel = cfg.expel_grades;
                self.say(
                    message("core-effects-grades-20")
                        .arg("amount", signed(amount))
                        .arg("g", g),
                );
                if g <= expel {
                    self.set_end(EndingCause::Expelled);
                }
            }
            Effect::Social { amount } => {
                s.social = (s.social + amount).clamp(0, 10);
                let v = s.social;
                self.say(
                    message("core-effects-social-10")
                        .arg("amount", signed(amount))
                        .arg("v", v),
                );
                self.update_social_condition();
            }
            Effect::Ects { amount } => {
                s.ects = (s.ects + amount).max(0);
                let v = s.ects;
                self.say(
                    message("core-effects-ects")
                        .arg("amount", signed(amount))
                        .arg("v", v),
                );
            }
            Effect::Resolve { amount } => {
                if let Some(enc) = enc {
                    enc.resolve += amount;
                    let name = content(
                        "enemy",
                        &enc.enemy,
                        "name",
                        &self.data.enemies[&enc.enemy].name,
                    );
                    let r = enc.resolve.max(0);
                    self.say(
                        message("core-effects-s-resolve")
                            .arg("name", &(name))
                            .arg("amount", signed(amount))
                            .arg("r", r),
                    );
                }
            }
            Effect::Draw { amount } => {
                let mut n = 0;
                for _ in 0..*amount {
                    if self.draw_card() {
                        n += 1;
                    }
                }
                if n > 0 {
                    self.say(message("core-effects-drew-card-s").arg("n", n));
                }
            }
            Effect::Peek { amount } => {
                // A smaller peek cannot make the student forget cards already seen before a draw.
                let count = (*amount as usize).max(self.deck_peek.len());
                self.deck_peek = self.deck.draw.iter().rev().take(count).cloned().collect();
                self.say(if self.deck_peek.is_empty() {
                    message("core-peek-empty")
                } else {
                    message("core-peek-revealed").arg("count", self.deck_peek.len())
                });
            }
            Effect::Bus { amount } => {
                s.bus_bonus += amount;
                self.say(message("core-effects-next-bus-roll").arg("amount", signed(amount)));
            }
            Effect::Rent { amount } => {
                if s.rent > 0 {
                    s.rent = (s.rent + amount).max(0);
                    let r = s.rent;
                    self.say(
                        message("core-effects-rent")
                            .arg("amount", signed(amount))
                            .arg("r", r),
                    );
                }
            }
            Effect::SetHousing { tier, rent } => {
                let idx = self.data.housing_index(tier).expect("validated");
                if idx <= s.housing {
                    self.say(message(
                        "core-effects-you-already-have-something-at-least-as-good",
                    ));
                } else {
                    s.housing = idx;
                    s.rent = rent.unwrap_or(cfg.housing[idx].rent);
                    s.home = Some(self.position.clone());
                    let msg = message("core-effects-new-home-at-rent")
                        .arg(
                            "v0",
                            content("housing", &cfg.housing[idx].id, "name", &cfg.housing[idx].name),
                        )
                        .arg(
                            "v1",
                            content(
                                "place",
                                &self.position,
                                "name",
                                self.node_name(&self.position),
                            ),
                        )
                        .arg("v2", self.student.rent);
                    self.say(msg);
                }
            }
            Effect::SpawnEnemy { enemy, node } => {
                let target = match node {
                    // Never under the student's feet or on top of another enemy.
                    Some(n)
                        if self.map().node(n).is_some()
                            && *n != self.position
                            && !self.node_enemies.contains_key(n) =>
                    {
                        Some(n.clone())
                    }
                    Some(_) => None,
                    None => {
                        let free: Vec<String> = self
                            .map()
                            .nodes
                            .iter()
                            .map(|n| n.id.clone())
                            .filter(|id| {
                                *id != self.position && !self.node_enemies.contains_key(id)
                            })
                            .collect();
                        self.rng.pick(&free).cloned()
                    }
                };
                if let Some(n) = target {
                    let msg = message("core-effects-appears-at")
                        .arg("node-id", n.as_str())
                        .arg(
                            "v0",
                            content("enemy", enemy, "name", &self.data.enemies[enemy].name),
                        )
                        .arg("v1", content("place", &n, "name", self.node_name(&n)));
                    self.node_enemies.insert(n, enemy.clone());
                    self.say(msg);
                }
            }
            Effect::MoveTo { node } => {
                if self.map().node(node).is_some() {
                    self.previous = std::mem::replace(&mut self.position, node.clone());
                    let msg = message("core-effects-you-end-up-at")
                        .arg("v0", content("place", node, "name", self.node_name(node)));
                    self.say(msg);
                }
            }
            Effect::Raid => {
                if self.housing().raidable {
                    self.say(message("core-effects-police-raid-on-your-squat"));
                    self.evict();
                }
            }
        }
    }
}
