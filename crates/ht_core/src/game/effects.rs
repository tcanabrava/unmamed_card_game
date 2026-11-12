//! Applying effects (money, grades, housing...) and eviction.

use super::*;

impl Game {
    pub(crate) fn evict(&mut self) {
        if self.student.housing == 0 {
            self.say("You have nothing left to lose. Literally.".to_string());
            self.set_end(EndingCause::Broke);
            return;
        }
        let old = self.housing().name.clone();
        self.student.housing -= 1;
        self.student.rent = self.housing().rent;
        let pos = self.position.clone();
        self.student.home = self.find_home(self.student.housing, &pos);
        let new = self.housing().name.clone();
        self.say(format!("EVICTED. You lose your {old}. New home: {new}."));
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
                    self.say(format!("  Money {amount:+} → €{}", m.max(0)));
                }
                if *amount < 0 && m <= 0 {
                    self.student.money = 0;
                    self.evict();
                }
            }
            Effect::Grades { amount } => {
                s.grades = (s.grades + amount).clamp(0, 20);
                let g = s.grades;
                let expel = cfg.expel_grades;
                self.say(format!("  Grades {amount:+} → {g}/20"));
                if g <= expel {
                    self.set_end(EndingCause::Expelled);
                }
            }
            Effect::Social { amount } => {
                s.social = (s.social + amount).clamp(0, 10);
                let v = s.social;
                let newly = v == 0 && !s.depressed;
                if newly {
                    s.depressed = true;
                }
                self.say(format!("  Social {amount:+} → {v}/10"));
                if newly {
                    self.say("  You are DEPRESSED. Everything takes longer.".to_string());
                }
            }
            Effect::Ects { amount } => {
                s.ects = (s.ects + amount).max(0);
                let v = s.ects;
                self.say(format!("  ECTS {amount:+} → {v}"));
            }
            Effect::Resolve { amount } => {
                if let Some(enc) = enc {
                    enc.resolve += amount;
                    let name = self.data.enemies[&enc.enemy].name.clone();
                    let r = enc.resolve.max(0);
                    self.say(format!("  {name}'s resolve {amount:+} → {r}"));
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
                    self.say(format!("  Drew {n} card(s)."));
                }
            }
            Effect::Peek { amount } => {
                self.deck_peek = self
                    .deck
                    .draw
                    .iter()
                    .rev()
                    .take(*amount as usize)
                    .cloned()
                    .collect();
                self.say(if self.deck_peek.is_empty() {
                    "Nothing left to peek at. The discard will be shuffled when you draw.".into()
                } else {
                    format!(
                        "You can look at the next {} cards until your next draw.",
                        self.deck_peek.len()
                    )
                });
            }
            Effect::Bus { amount } => {
                s.bus_bonus += amount;
                self.say(format!("  Next bus roll {amount:+}"));
            }
            Effect::Rent { amount } => {
                if s.rent > 0 {
                    s.rent = (s.rent + amount).max(0);
                    let r = s.rent;
                    self.say(format!("  Rent {amount:+} → €{r}"));
                }
            }
            Effect::SetHousing { tier, rent } => {
                let idx = self.data.housing_index(tier).expect("validated");
                if idx <= s.housing {
                    self.say("  You already have something at least as good.".to_string());
                } else {
                    s.housing = idx;
                    s.rent = rent.unwrap_or(cfg.housing[idx].rent);
                    s.home = Some(self.position.clone());
                    let msg = format!(
                        "  New home: {} at {} (rent €{}).",
                        cfg.housing[idx].name,
                        self.node_name(&self.position),
                        self.student.rent
                    );
                    self.say(msg);
                }
            }
            Effect::SpawnEnemy { enemy, node } => {
                let target = match node {
                    Some(n) if self.map().node(n).is_some() => Some(n.clone()),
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
                    let msg = format!(
                        "  {} appears at {}.",
                        self.data.enemies[enemy].name,
                        self.node_name(&n)
                    );
                    self.node_enemies.insert(n, enemy.clone());
                    self.say(msg);
                }
            }
            Effect::MoveTo { node } => {
                if self.map().node(node).is_some() {
                    self.previous = std::mem::replace(&mut self.position, node.clone());
                    let msg = format!("  You end up at {}.", self.node_name(node));
                    self.say(msg);
                }
            }
            Effect::Raid => {
                if self.housing().raidable {
                    self.say("  Police raid on your squat!".to_string());
                    self.evict();
                }
            }
        }
    }
}
