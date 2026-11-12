//! Player actions outside encounters: bus, travel, node options, draft.

use super::*;

impl Game {
    /// Bus phase: play a help card or a bus modifier.
    pub fn play_card(&mut self, hand_index: usize) -> ActionResult {
        if !matches!(self.phase, Phase::Bus) {
            return Err("You can only play cards like this before rolling the bus.".into());
        }
        let id = self.hand.get(hand_index).ok_or("No such card.")?.clone();
        let data = Arc::clone(&self.data);
        let card = &data.cards[&id];
        match card.kind {
            CardKind::Help => {
                self.discard_from_hand(&[hand_index]);
                let good = card.good.as_ref().expect("validated");
                self.say(format!("You play “{}”. {}", card.name, good.text));
                self.apply_effects(&good.effects, None);
            }
            CardKind::Modifier if card.bus_bonus != 0 => {
                self.discard_from_hand(&[hand_index]);
                self.student.bus_bonus += card.bus_bonus;
                self.say(format!(
                    "You play “{}”: bus {:+}.",
                    card.name, card.bus_bonus
                ));
            }
            _ => {
                return Err(format!(
                    "“{}” can only be played in an encounter.",
                    card.name
                ));
            }
        }
        self.settle();
        Ok(())
    }

    pub fn roll_bus(&mut self) -> ActionResult {
        if !matches!(self.phase, Phase::Bus) {
            return Err("Not the time to roll the bus.".into());
        }
        let roll = self.rng.die(6) as i32;
        let season_mod = self.season().bus_modifier;
        let mut steps = roll + season_mod + self.student.bus_bonus;
        let mut msg = format!(
            "{}: rolled {roll}",
            if self.map().navigation.is_some() {
                "Movement"
            } else {
                "Bus"
            }
        );
        if season_mod != 0 {
            msg += &format!(", season {season_mod:+}");
        }
        if self.student.bus_bonus != 0 {
            msg += &format!(", bonus {:+}", self.student.bus_bonus);
        }
        if self.student.depressed {
            steps = (steps + 1) / 2;
            msg += ", halved (depressed)";
        }
        let steps = steps.max(0) as u32;
        self.student.bus_bonus = 0;
        self.say(format!(
            "{msg} → you can travel {steps} {}.",
            self.map().movement_unit(steps)
        ));
        self.present_roll(6, roll as u32, format!("{msg} → {steps} movement points"));
        self.phase = Phase::Move { steps };
        Ok(())
    }

    pub fn travel(&mut self, node: &str) -> ActionResult {
        if !self.destinations().iter().any(|(n, _)| n == node) {
            return Err(format!("You can't reach '{node}' from here."));
        }
        self.previous = std::mem::replace(&mut self.position, node.to_string());
        self.arrive();
        self.settle();
        Ok(())
    }

    pub fn choose_option(&mut self, index: usize) -> ActionResult {
        if !matches!(self.phase, Phase::Node) {
            return Err("There is nothing to choose right now.".into());
        }
        let opt = self
            .node_options()
            .into_iter()
            .nth(index)
            .ok_or("No such option.")?;
        if !opt.available {
            return Err("You can't do that right now.".into());
        }
        match opt.kind {
            NodeOptionKind::Action(i) => {
                let data = Arc::clone(&self.data);
                let kind = &self.map().node(&self.position).expect("current node").kind;
                let action = &data.node_types[kind].actions[i];
                self.say(format!("▶ {}", action.label));
                let cost = self.scaled_cost(action.cost);
                if cost > 0 {
                    self.apply_effects(&[Effect::Money { amount: -cost }], None);
                }
                if let Some(t) = &action.text {
                    self.say(t.clone());
                }
                if let Some(enemy) = &action.encounter {
                    if self.pending_end.is_none() {
                        self.start_encounter(
                            enemy,
                            Context::NodeAction,
                            Source::Action(action.on_win.clone()),
                        );
                    }
                } else {
                    self.apply_effects(&action.effects, None);
                    self.system_turn();
                }
            }
            NodeOptionKind::Rest => {
                self.say("You rest.".to_string());
                let cfg = &self.data.config;
                let (draw, social) = (cfg.rest_draw, cfg.rest_social);
                self.apply_effects(
                    &[
                        Effect::Draw { amount: draw },
                        Effect::Social { amount: social },
                    ],
                    None,
                );
                self.system_turn();
            }
            NodeOptionKind::Exit => {
                let mut pool: Vec<String> = self.data.cards.keys().cloned().collect();
                self.rng.shuffle(&mut pool);
                pool.truncate(self.data.config.draft_choices);
                self.say("Chapter cleared! Choose a card to take with you.".to_string());
                self.phase = Phase::Draft { choices: pool };
            }
            NodeOptionKind::Leave => self.system_turn(),
        }
        self.settle();
        Ok(())
    }

    pub fn choose_draft(&mut self, index: usize) -> ActionResult {
        let Phase::Draft { choices } = &self.phase else {
            return Err("Nothing to choose.".into());
        };
        let id = choices.get(index).ok_or("No such card.")?.clone();
        self.add_card(&id);
        self.map_index += 1;
        if self.map_index >= self.data.maps.len() {
            self.start_exam();
        } else {
            self.load_map(self.map_index);
            let map = self.map();
            let msg = format!(
                "══ {} ══\n{}\nGoal: {}",
                map.name,
                map.intro,
                self.objective_text()
            );
            self.say(msg);
            self.system_turn();
        }
        self.settle();
        Ok(())
    }
}
