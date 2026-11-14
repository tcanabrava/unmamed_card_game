//! Encounters: the d20 exchanges between the student and an enemy.

use super::*;

impl Game {
    fn record_exchange(
        &mut self,
        before: &Student,
        resolve: i32,
        enc: &Encounter,
        card: Option<String>,
        success: Option<bool>,
        roll_sequence: Option<u64>,
    ) {
        let mut changes = student_changes(before, &self.student);
        if enc.resolve != resolve {
            changes.push(BattleChange {
                stat: BattleStat::Resolve,
                amount: enc.resolve - resolve,
            });
        }
        self.battle_feedback.push(BattleExchange {
            enemy: enc.enemy.clone(),
            card,
            success,
            roll_sequence,
            result: None,
            changes,
        });
    }
    /// Encounter: play an action or help card, plus roll modifiers.
    pub fn encounter_play(&mut self, card_index: usize, modifiers: &[usize]) -> ActionResult {
        let Phase::Encounter(enc) = &self.phase else {
            return Err(message("core-encounter-error-you-are-not-in-an-encounter"));
        };
        let data = Arc::clone(&self.data);
        let cfg = &data.config;

        let mut used: Vec<usize> = modifiers.to_vec();
        used.push(card_index);
        used.sort_unstable();
        used.dedup();
        if used.len() != modifiers.len() + 1 || used.iter().any(|i| *i >= self.hand.len()) {
            return Err(message("core-encounter-error-invalid-card-choice"));
        }
        if modifiers.len() > cfg.max_modifiers {
            return Err(
                message("core-encounter-error-you-can-use-at-most-modifiers")
                    .arg("v0", cfg.max_modifiers),
            );
        }
        let card = &data.cards[&self.hand[card_index]];
        if card.kind == CardKind::Modifier {
            return Err(message(
                "core-encounter-error-pick-an-action-or-help-card-first-modifiers-go-with-it",
            ));
        }
        let mut bonus = 0;
        for &m in modifiers {
            let c = &data.cards[&self.hand[m]];
            if c.kind != CardKind::Modifier || c.roll_bonus == 0 {
                return Err(message("core-encounter-error-isn-t-a-roll-modifier")
                    .arg("v0", content("card", &c.id, "name", &c.name)));
            }
            bonus += c.roll_bonus;
        }
        if card.kind == CardKind::Help && !modifiers.is_empty() {
            return Err(message(
                "core-encounter-error-help-cards-don-t-roll-so-modifiers-would-be-wasted",
            ));
        }
        let counter = card.counters.contains(&enc.intent);

        let Phase::Encounter(mut enc) = std::mem::replace(&mut self.phase, Phase::Node) else {
            unreachable!()
        };
        self.discard_from_hand(&used);
        self.say(
            message("core-encounter-you-play")
                .arg("v0", content("card", &card.id, "name", &card.name)),
        );

        let before = self.student.clone();
        let resolve_before = enc.resolve;
        let success = match card.kind {
            CardKind::Help => {
                enc.last_roll = None;
                true
            }
            _ => {
                let roll = self.rng.die(20);
                let counter_bonus = if counter { cfg.counter_bonus } else { 0 };
                // The System spoils the roll with the smallest modifier that is enough.
                let spoilers: Vec<i32> = self
                    .system_hand
                    .iter()
                    .map(|id| data.system_cards[id].amount)
                    .collect();
                let attack =
                    ht_battle::attack(roll, bonus + counter_bonus, card.difficulty, &spoilers);
                let (total, success) = (attack.total, attack.success);
                let mut system_modifier = None;
                if let Some(i) = attack.spoiler {
                    let id = self.system_hand.remove(i);
                    let sc = &data.system_cards[&id];
                    self.say(
                        message("core-encounter-the-system-plays")
                            .arg("v0", content("system", &sc.id, "name", &sc.name))
                            .arg("v1", signed(sc.amount))
                            .arg("v2", content("system", &sc.id, "text", &sc.text)),
                    );
                    self.system_modifiers.discard.push(id.clone());
                    system_modifier = Some(id);
                }
                let optional = |id: &str, value: i32| {
                    if value == 0 {
                        Message::default()
                    } else {
                        message(id).arg("bonus", signed(value))
                    }
                };
                let msg = message("core-action-roll")
                    .arg("roll", roll)
                    .arg("modifiers", optional("roll-modifiers", bonus))
                    .arg("counter", optional("roll-counter", counter_bonus))
                    .arg(
                        "system",
                        optional(
                            "roll-system",
                            system_modifier
                                .as_ref()
                                .map_or(0, |id| data.system_cards[id].amount),
                        ),
                    )
                    .arg("total", total)
                    .arg("difficulty", card.difficulty)
                    .arg(
                        "result",
                        message(if success {
                            "core-roll-success"
                        } else {
                            "core-roll-fail"
                        }),
                    )
                    .arg(
                        "natural",
                        match roll {
                            20 => message("core-natural-twenty"),
                            1 => message("core-natural-one"),
                            _ => Message::default(),
                        },
                    );
                self.present_roll(20, roll, msg.clone());
                self.say(msg);
                enc.last_roll = Some(RollInfo {
                    card: card.id.clone(),
                    roll,
                    modifiers: bonus,
                    counter,
                    system_modifier,
                    total,
                    difficulty: card.difficulty,
                    success,
                });
                success
            }
        };

        let outcome = if success {
            card.good.as_ref()
        } else {
            card.bad.as_ref()
        }
        .expect("validated");
        self.say(content(
            "card",
            &card.id,
            if success { "good" } else { "bad" },
            &outcome.text,
        ));
        self.apply_effects(&outcome.effects, Some(&mut enc));
        if success {
            self.say(message("core-encounter-you-block").arg(
                "v0",
                content(
                    "intent",
                    &enc.intent,
                    "name",
                    &data.enemy_cards[&enc.intent].name,
                ),
            ));
        } else {
            self.intent_hits(&mut enc);
        }
        self.record_exchange(
            &before,
            resolve_before,
            &enc,
            Some(card.id.clone()),
            Some(success),
            if card.kind == CardKind::Action {
                self.dice_roll.as_ref().map(|roll| roll.sequence)
            } else {
                None
            },
        );
        self.after_exchange(enc);
        self.settle();
        Ok(())
    }

    /// Encounter: take the hit without playing anything.
    pub fn encounter_pass(&mut self) -> ActionResult {
        let Phase::Encounter(_) = &self.phase else {
            return Err(message("core-encounter-error-you-are-not-in-an-encounter"));
        };
        let Phase::Encounter(mut enc) = std::mem::replace(&mut self.phase, Phase::Node) else {
            unreachable!()
        };
        self.say(message("core-encounter-you-say-nothing"));
        enc.last_roll = None;
        let before = self.student.clone();
        let resolve = enc.resolve;
        self.intent_hits(&mut enc);
        self.record_exchange(&before, resolve, &enc, None, None, None);
        self.after_exchange(enc);
        self.settle();
        Ok(())
    }

    /// Encounter: take the hit and run back to the previous node.
    pub fn encounter_flee(&mut self) -> ActionResult {
        let Phase::Encounter(_) = &self.phase else {
            return Err(message("core-encounter-error-you-are-not-in-an-encounter"));
        };
        let Phase::Encounter(mut enc) = std::mem::replace(&mut self.phase, Phase::Node) else {
            unreachable!()
        };
        let before = self.student.clone();
        let resolve = enc.resolve;
        self.intent_hits(&mut enc);
        self.record_exchange(&before, resolve, &enc, None, None, None);
        self.end_encounter(enc, EncounterResult::Fled);
        self.settle();
        Ok(())
    }

    pub(crate) fn start_encounter(&mut self, enemy_id: &str, context: Context, source: Source) {
        let data = Arc::clone(&self.data);
        let enemy = &data.enemies[enemy_id];
        let fight = ht_battle::Fight::start(
            enemy_id,
            enemy.resolve,
            enemy.patience,
            enemy.deck.clone(),
            &mut self.rng,
        );
        self.say(
            message("core-encounter-")
                .arg("v0", content("enemy", &enemy.id, "name", &enemy.name))
                .arg("v1", content("enemy", &enemy.id, "text", &enemy.text)),
        );
        let mut drawn = 0;
        while self.hand.len() < data.config.encounter_refill && self.draw_card() {
            drawn += 1;
        }
        if drawn > 0 {
            self.say(message("core-encounter-you-gather-your-thoughts-card").arg("drawn", drawn));
        }
        let enc = Encounter {
            fight,
            context,
            source,
            last_roll: None,
        };
        self.announce_intent(&enc);
        self.phase = Phase::Encounter(enc);
    }

    pub(crate) fn announce_intent(&mut self, enc: &Encounter) {
        let e = &self.data.enemies[&enc.enemy];
        let i = &self.data.enemy_cards[&enc.intent];
        let msg = message("core-encounter-prepares")
            .arg("v0", content("enemy", &e.id, "name", &e.name))
            .arg("v1", content("intent", &i.id, "name", &i.name))
            .arg("v2", content("intent", &i.id, "text", &i.text));
        self.say(msg);
    }

    pub(crate) fn intent_hits(&mut self, enc: &mut Encounter) {
        let data = Arc::clone(&self.data);
        let intent = &data.enemy_cards[&enc.intent];
        self.say(
            message("core-encounter-hits-you")
                .arg("v0", content("intent", &intent.id, "name", &intent.name)),
        );
        self.apply_effects(&intent.effects, Some(enc));
    }

    pub(crate) fn after_exchange(&mut self, mut enc: Encounter) {
        match enc.end_exchange() {
            ht_battle::Standing::Won => self.end_encounter(enc, EncounterResult::Won),
            ht_battle::Standing::Lost => self.end_encounter(enc, EncounterResult::Lost),
            ht_battle::Standing::Continues => {
                if self.pending_end.is_none() {
                    self.announce_intent(&enc);
                }
                self.phase = Phase::Encounter(enc);
            }
        }
    }

    pub(crate) fn end_encounter(&mut self, enc: Encounter, result: EncounterResult) {
        let data = Arc::clone(&self.data);
        let enemy = &data.enemies[&enc.enemy];
        let before = self.student.clone();
        match result {
            EncounterResult::Won => {
                self.say(
                    message("core-encounter-you-beat")
                        .arg("v0", content("enemy", &enemy.id, "name", &enemy.name)),
                );
                self.apply_effects(&enemy.win, None);
                if let Source::Action(on_win) = &enc.source {
                    self.apply_effects(on_win, None);
                }
                if let Some(r) = self.rng.pick(&enemy.rewards).cloned() {
                    self.add_card(&r);
                }
            }
            EncounterResult::Lost => {
                self.say(
                    message("core-encounter-wins-they-always-do")
                        .arg("v0", content("enemy", &enemy.id, "name", &enemy.name)),
                );
                self.apply_effects(&enemy.lose, None);
            }
            EncounterResult::Fled => {
                self.say(message("core-encounter-you-run"));
                self.position = self.previous.clone();
                let msg = message("core-encounter-you-are-back-at").arg(
                    "v0",
                    content(
                        "place",
                        &self.position,
                        "name",
                        self.node_name(&self.position),
                    ),
                );
                self.say(msg);
            }
        }
        let changes = student_changes(&before, &self.student);
        if let Some(feedback) = self
            .battle_feedback
            .last_mut()
            .filter(|feedback| feedback.enemy == enc.enemy)
        {
            feedback.result = Some(result);
            feedback.changes.extend(changes);
        }
        if result != EncounterResult::Fled
            && let Some(m) = &enemy.memory
        {
            self.remember(m.clone());
        }
        match &enc.source {
            Source::NodeEnemy(n) if result == EncounterResult::Won => {
                self.node_enemies.remove(n);
            }
            Source::Police if result != EncounterResult::Fled => {
                self.police = self.map().police_start.clone();
                self.police_cooldown = self.data.config.police_cooldown;
            }
            _ => {}
        }
        if self.pending_end.is_some() {
            return;
        }
        match enc.context {
            Context::Arrival if result == EncounterResult::Won => self.phase = Phase::Node,
            Context::Arrival | Context::NodeAction => self.system_turn(),
            Context::SystemTurn => self.start_round(),
        }
    }
}

fn student_changes(before: &Student, after: &Student) -> Vec<BattleChange> {
    [
        (BattleStat::Money, after.money - before.money),
        (BattleStat::Grades, after.grades - before.grades),
        (BattleStat::Social, after.social - before.social),
        (BattleStat::Credits, after.ects - before.ects),
        (
            BattleStat::Housing,
            after.housing as i32 - before.housing as i32,
        ),
        (BattleStat::Rent, after.rent - before.rent),
    ]
    .into_iter()
    .filter(|(_, amount)| *amount != 0)
    .map(|(stat, amount)| BattleChange { stat, amount })
    .collect()
}

#[cfg(test)]
mod feedback_tests {
    use super::*;
    fn game() -> Game {
        let data = Arc::new(
            GameData::load(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/data")).unwrap(),
        );
        let mut game = Game::new(data, 1867);
        let enemy = game.data.enemies.keys().next().unwrap().clone();
        game.start_encounter(&enemy, Context::NodeAction, Source::Action(vec![]));
        if let Phase::Encounter(enc) = &mut game.phase {
            enc.patience = 100;
            enc.resolve = 100;
        }
        game
    }
    #[test]
    fn feedback_reports_clamped_losses_and_is_not_replayed_after_resume() {
        let mut game = game();
        let intent = game
            .data
            .enemy_cards
            .values()
            .find(|card| {
                card.effects
                    .iter()
                    .any(|effect| matches!(effect, Effect::Social { amount } if *amount <= -1))
            })
            .unwrap()
            .id
            .clone();
        if let Phase::Encounter(enc) = &mut game.phase {
            enc.intent = intent;
        }
        game.student.social = 1;
        game.encounter_pass().unwrap();
        let feedback = game.drain_battle_feedback();
        assert_eq!(feedback.len(), 1);
        assert!(feedback[0].changes.contains(&BattleChange {
            stat: BattleStat::Social,
            amount: -1
        }));
        assert!(game.drain_battle_feedback().is_empty());
        let snapshot = game.snapshot().unwrap();
        let mut restored = snapshot.restore(game.data.clone()).unwrap();
        assert!(restored.drain_battle_feedback().is_empty());
    }
    #[test]
    fn final_card_keeps_damage_success_and_victory_feedback() {
        let mut game = game();
        let id = game
            .data
            .cards
            .values()
            .find(|card| card.kind == CardKind::Help)
            .unwrap()
            .id
            .clone();
        let mut data = (*game.data).clone();
        data.cards
            .get_mut(&id)
            .unwrap()
            .good
            .as_mut()
            .unwrap()
            .effects = vec![Effect::Resolve { amount: -1 }];
        game.data = Arc::new(data);
        game.hand = vec![id.clone()];
        if let Phase::Encounter(enc) = &mut game.phase {
            enc.resolve = 1;
        }
        game.encounter_play(0, &[]).unwrap();
        let feedback = game.drain_battle_feedback();
        assert_eq!(feedback[0].success, Some(true));
        assert_eq!(feedback[0].card, Some(id));
        assert_eq!(feedback[0].result, Some(EncounterResult::Won));
        assert!(feedback[0].changes.contains(&BattleChange {
            stat: BattleStat::Resolve,
            amount: -1
        }));
    }
}
