//! Player actions outside encounters: bus, travel, node options, draft.

use super::*;

impl Game {
    /// Bus phase: play a help card or a bus modifier.
    pub fn play_card(&mut self, hand_index: usize) -> ActionResult {
        if !matches!(self.phase, Phase::Bus) {
            return Err(message(
                "core-actions-error-you-can-only-play-cards-like-this-before-rolling-the-bus",
            ));
        }
        let id = self
            .hand
            .get(hand_index)
            .ok_or_else(|| message("core-actions-error-no-such-card"))?
            .clone();
        let data = Arc::clone(&self.data);
        let card = &data.cards[&id];
        match card.kind {
            CardKind::Help => {
                self.discard_from_hand(&[hand_index]);
                let good = card.good.as_ref().expect("validated");
                self.say(
                    message("core-actions-you-play")
                        .arg("v0", content("card", &card.id, "name", &card.name))
                        .arg("v1", content("card", &card.id, "good", &good.text)),
                );
                self.apply_effects(&good.effects, None);
            }
            CardKind::Modifier if card.bus_bonus != 0 => {
                self.discard_from_hand(&[hand_index]);
                self.student.bus_bonus += card.bus_bonus;
                self.say(
                    message("core-actions-you-play-bus")
                        .arg("v0", content("card", &card.id, "name", &card.name))
                        .arg("v1", signed(card.bus_bonus)),
                );
            }
            _ => {
                return Err(
                    message("core-actions-error-can-only-be-played-in-an-encounter")
                        .arg("v0", content("card", &card.id, "name", &card.name)),
                );
            }
        }
        self.settle();
        Ok(())
    }

    pub fn roll_bus(&mut self) -> ActionResult {
        if !matches!(self.phase, Phase::Bus) {
            return Err(message("core-actions-error-not-the-time-to-roll-the-bus"));
        }
        let roll = self.rng.die(6) as i32;
        let season_mod = self.season().bus_modifier;
        let mut steps = roll + season_mod + self.student.bus_bonus;
        let bonus = self.student.bus_bonus;
        if self.student.depressed {
            steps = (steps + 1) / 2;
        }
        let steps = steps.max(0) as u32;
        self.student.bus_bonus = 0;
        let optional = |id: &str, value: i32| {
            if value == 0 {
                Message::default()
            } else {
                message(id).arg("bonus", signed(value))
            }
        };
        let rolled = message("core-movement-roll")
            .arg(
                "kind",
                message(if self.map().navigation.is_some() {
                    "core-movement-label"
                } else {
                    "core-bus-label"
                }),
            )
            .arg("roll", roll)
            .arg("season", optional("core-movement-season", season_mod))
            .arg("bonus", optional("core-movement-bonus", bonus))
            .arg(
                "condition",
                if self.student.depressed {
                    message("core-movement-depressed")
                } else {
                    Message::default()
                },
            );
        self.say(
            message("core-movement-travel")
                .arg("roll", rolled.clone())
                .arg("count", steps)
                .arg(
                    "unit",
                    message(if self.map().navigation.is_some() {
                        "core-movement-unit"
                    } else {
                        "core-stop-unit"
                    })
                    .arg("count", steps),
                ),
        );
        self.present_roll(
            6,
            roll as u32,
            message("core-movement-points")
                .arg("roll", rolled)
                .arg("count", steps),
        );
        self.phase = Phase::Move { steps };
        Ok(())
    }

    pub fn travel(&mut self, node: &str) -> ActionResult {
        if !self.destinations().iter().any(|(n, _)| n == node) {
            return Err(message("core-actions-error-you-can-t-reach-from-here").arg("node", node));
        }
        self.previous = std::mem::replace(&mut self.position, node.to_string());
        self.arrive();
        self.settle();
        Ok(())
    }

    pub fn choose_option(&mut self, index: usize) -> ActionResult {
        if !matches!(self.phase, Phase::Node) {
            return Err(message(
                "core-actions-error-there-is-nothing-to-choose-right-now",
            ));
        }
        let opt = self
            .node_options()
            .into_iter()
            .nth(index)
            .ok_or_else(|| message("core-actions-error-no-such-option"))?;
        if !opt.available {
            return Err(message("core-actions-error-you-can-t-do-that-right-now"));
        }
        match opt.kind {
            NodeOptionKind::Action(i) => {
                let data = Arc::clone(&self.data);
                let kind = self
                    .map()
                    .node(&self.position)
                    .expect("current node")
                    .kind
                    .clone();
                let action = &data.node_types[&kind].actions[i];
                self.say(message("core-actions-").arg(
                    "v0",
                    content("action", &format!("{kind}-{i}"), "label", &action.label),
                ));
                let cost = self.scaled_cost(action.cost);
                if cost > 0 {
                    self.apply_effects(&[Effect::Money { amount: -cost }], None);
                }
                if let Some(t) = &action.text {
                    self.say(content("action", &format!("{kind}-{i}"), "text", t));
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
            NodeOptionKind::Store => self.phase = Phase::Store,
            NodeOptionKind::Rest => {
                self.say(message("core-actions-you-rest"));
                let cfg = &self.data.config;
                let (draw, social) = (cfg.rest_draw, cfg.rest_social);
                self.apply_effects(
                    &[
                        Effect::Draw { amount: draw },
                        Effect::Social { amount: social },
                    ],
                    None,
                );
                let sleep = self.data.injuries.as_ref().map_or(0, |i| i.sleep);
                self.heal(sleep);
                self.system_turn();
            }
            NodeOptionKind::Hospital => {
                let price = self.hospital_price(&self.position).expect("offered here");
                self.say(message("core-actions-hospital"));
                self.apply_effects(&[Effect::Money { amount: -price }], None);
                // Sleeping it off takes the turn. A doctor takes the money.
                self.heal(self.student.injury);
            }
            NodeOptionKind::Garment(index) => self.change_clothes(index),
            NodeOptionKind::CallHome => {
                self.student.called_home = true;
                self.say(message("core-actions-call-home"));
                self.apply_effect(
                    &Effect::Social {
                        amount: self.data.config.depression_recover,
                    },
                    None,
                );
                self.system_turn();
            }
            NodeOptionKind::Exit => {
                if let Some(boss) = self.data.boss(self.map_index) {
                    let enemy = boss.enemy.clone();
                    self.start_encounter(&enemy, Context::NodeAction, Source::Boss);
                } else {
                    self.clear_chapter();
                }
            }
            NodeOptionKind::Leave => self.system_turn(),
        }
        self.settle();
        Ok(())
    }

    /// The way out is open: offer the cards to take along. The rules call this
    /// after the boss; diagnostic fixtures call it to skip the fight.
    pub fn clear_chapter(&mut self) {
        let mut pool: Vec<String> = self.data.cards.keys().cloned().collect();
        self.rng.shuffle(&mut pool);
        let slots = self.data.config.draft_choices;
        let data = Arc::clone(&self.data);
        data.deal_by_rarity(&mut self.rng, &mut pool, slots);
        let mut pool = self.deck_style.draft(&self.data, pool);
        let profile = self.data.battle_profile(self.map_index);
        if let Some(id) = profile.draft.get(self.deck_style.course())
            && !pool.contains(id)
            && let Some(slot) = pool.first_mut()
        {
            *slot = id.clone();
        }
        self.say(message(
            "core-actions-chapter-cleared-choose-a-card-to-take-with-you",
        ));
        self.phase = Phase::Draft { choices: pool };
    }

    pub fn choose_draft(&mut self, index: usize) -> ActionResult {
        let Phase::Draft { choices } = &self.phase else {
            return Err(message("core-actions-error-nothing-to-choose"));
        };
        let id = choices
            .get(index)
            .ok_or_else(|| message("core-actions-error-no-such-card"))?
            .clone();
        self.add_card(&id);
        self.map_index += 1;
        if self.map_index >= self.data.maps.len() {
            self.start_exam();
        } else {
            self.load_map(self.map_index);
            let map = self.map();
            let title = content("chapter", &map.id, "name", &map.name);
            let intro = content("chapter", &map.id, "intro", &map.intro);
            self.say_chapter(title, intro);
            if self.data.battle_profile(self.map_index).course_perk
                && !self.data.battle_profile(self.map_index - 1).course_perk
            {
                self.say(self.deck_style.perk());
            }
            self.system_turn();
        }
        self.settle();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn help_recovers_before_the_roll_and_later_stress_starts_a_fresh_clock() {
        let mut game = test_game();
        game.apply_effect(&Effect::Social { amount: -10 }, None);
        game.student.depressed_rounds = game.data.config.burnout_rounds - 1;
        game.apply_effect(&Effect::Social { amount: 1 }, None);
        assert!(game.status().contains("Burnout in 1 turn · Reach 3 Social"));
        game.hand[0] = "portuguese_cafe".into();
        game.play_card(0).unwrap();
        assert_eq!(game.student.social, 3);
        assert!(game.burnout_warning().is_none());
        assert_eq!(game.student.depressed_rounds, 0);
        game.student.bus_bonus = 2;
        game.roll_bus().unwrap();
        let roll = game.dice_roll.as_ref().unwrap().value;
        assert!(matches!(game.phase, Phase::Move { steps } if steps == roll + 2));
        game.apply_effect(&Effect::Social { amount: -1 }, None);
        assert!(!game.student.depressed);
        game.apply_effect(&Effect::Social { amount: -2 }, None);
        game.start_round();
        assert_eq!(game.student.depressed_rounds, 1);
        assert!(game.status().contains("Burnout in 9 turns"));
    }

    #[test]
    fn call_home_works_during_closure_and_stays_spent_across_saves_and_chapters() {
        let mut game = test_game();
        game.phase = Phase::Node;
        game.police_cooldown = 2;
        game.laws.insert(
            game.position.clone(),
            ActiveLaw {
                law: "curfew".into(),
                expires: game.round + 3,
            },
        );
        let call = |g: &Game| {
            g.node_options()
                .iter()
                .position(|o| o.kind == NodeOptionKind::CallHome)
        };
        assert_eq!(call(&game), None);
        game.apply_effect(&Effect::Social { amount: -10 }, None);
        game.student.depressed_rounds = game.data.config.burnout_rounds - 1;
        let mut skip = game.clone();
        skip.start_round();
        skip.settle();
        assert!(matches!(
            skip.phase,
            Phase::GameOver {
                cause: EndingCause::Burnout,
                ..
            }
        ));
        let index = call(&game).unwrap();
        assert!(game.node_options()[index].label.contains("+3 Social"));
        game.choose_option(index).unwrap();
        assert_eq!(game.round, 2);
        assert!(!game.student.depressed);
        assert_eq!(game.student.depressed_rounds, 0);
        let mut loaded = game.snapshot().unwrap().restore(game.data.clone()).unwrap();
        loaded.load_map(1);
        loaded.apply_effect(&Effect::Social { amount: -10 }, None);
        loaded.phase = Phase::Node;
        assert_eq!(call(&loaded), None);
    }

    fn test_game() -> Game {
        let data = Arc::new(
            GameData::load(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/data")).unwrap(),
        );
        Game::new(data, 42)
    }

    #[test]
    fn classes_rotate_in_one_slot_and_pay_the_advertised_credits() {
        let mut base = test_game();
        base.position = base
            .map()
            .nodes
            .iter()
            .find(|n| n.kind == "university")
            .unwrap()
            .id
            .clone();
        base.phase = Phase::Node;
        for (round, opponent, credits) in [
            (1, "bad_professor", 8),
            (2, "sabotaging_colleague", 6),
            (3, "exam_proctor", 10),
            (4, "bad_professor", 8),
        ] {
            let mut game = base.clone();
            game.round = round;
            let options = game.node_options();
            assert_eq!(
                options
                    .iter()
                    .filter(|o| matches!(o.kind, NodeOptionKind::Action(_)))
                    .count(),
                3
            );
            assert_eq!(options[1].label, "Study in the library");
            assert_eq!(options[2].label, "Apply for a student residence");
            game.choose_option(0).unwrap();
            let Phase::Encounter(enc) = std::mem::replace(&mut game.phase, Phase::Node) else {
                panic!()
            };
            assert_eq!(enc.enemy, opponent);
            game.end_encounter(enc, EncounterResult::Won);
            assert_eq!(game.student.ects, credits);
        }
    }
}
