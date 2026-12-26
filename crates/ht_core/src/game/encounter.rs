//! Symmetric discourse battles. The host owns decks and rewards; ht_battle owns card arithmetic.
use super::*;
use ht_battle::{Side, Standing};

impl Game {
    /// Start a reproducible fight with the normal starting deck and enemy AI.
    pub fn practice_battle(data: Arc<GameData>, seed: u64, enemy: &str) -> Result<Self, String> {
        Self::practice_with_deck(data, seed, enemy, DeckStyle::Mixed)
    }

    pub fn practice_with_deck(
        data: Arc<GameData>,
        seed: u64,
        enemy: &str,
        style: DeckStyle,
    ) -> Result<Self, String> {
        Self::practice_in_season(data, seed, enemy, style, BattleSeason::Summer)
    }

    pub fn practice_in_season(
        data: Arc<GameData>,
        seed: u64,
        enemy: &str,
        style: DeckStyle,
        season: BattleSeason,
    ) -> Result<Self, String> {
        if !data.enemies.contains_key(enemy) {
            return Err(format!(
                "Unknown opponent '{enemy}'. Choose from {}",
                data.enemies.keys().cloned().collect::<Vec<_>>().join(", ")
            ));
        }
        let mut game = Self::new_with_deck(data, seed, None, style)?;
        if season.chapter() >= game.data.maps.len() {
            return Err(format!("Missing chapter for {}", season.id()));
        }
        if season != BattleSeason::Summer {
            game.load_map(season.chapter());
        }
        game.start_encounter(enemy, Context::Practice, Source::Action(Vec::new()));
        Ok(game)
    }

    fn record_battle(
        &mut self,
        enc: &Encounter,
        id: String,
        opponent: bool,
        card: ht_battle::Card,
        play: ht_battle::PlayedCard,
    ) {
        let result = &play.result;
        let mut changes = if result.damage > 0 {
            vec![BattleChange {
                stat: if opponent {
                    BattleStat::Composure
                } else {
                    BattleStat::Resolve
                },
                amount: -result.damage,
            }]
        } else {
            Vec::new()
        };
        for (amount, stat) in [
            (
                result.shield,
                if opponent {
                    BattleStat::EnemyShield
                } else {
                    BattleStat::Shield
                },
            ),
            (
                result.growth,
                if opponent {
                    BattleStat::EnemyGrowth
                } else {
                    BattleStat::Growth
                },
            ),
            (
                result.temporary,
                if opponent {
                    BattleStat::EnemyPower
                } else {
                    BattleStat::Power
                },
            ),
        ] {
            if amount != 0 {
                changes.push(BattleChange { stat, amount });
            }
        }
        let detail = crate::message::battle_effect(card.kind, result);
        let name = if opponent {
            content("intent", &id, "name", &self.data.enemy_cards[&id].name)
        } else {
            content("card", &id, "name", &self.data.cards[&id].name)
        };
        let actor = if opponent {
            content(
                "enemy",
                &enc.enemy,
                "name",
                &self.data.enemies[&enc.enemy].name,
            )
        } else {
            message("discourse-you")
        };
        self.say(
            message("discourse-play")
                .arg("actor", actor)
                .arg("card", name)
                .arg("effect", detail.clone()),
        );
        self.battle_feedback.push(BattleExchange {
            enemy: enc.enemy.clone(),
            play: Some(play),
            card: Some(id),
            success: Some(true),
            roll_sequence: None,
            result: None,
            changes,
            opponent,
            detail,
            kind: Some(card.kind),
        });
    }
    pub fn encounter_roll(&mut self) -> ActionResult {
        let Phase::Encounter(enc) = &mut self.phase else {
            return Err(message("core-encounter-error-you-are-not-in-an-encounter"));
        };
        let value = enc.roll_player(&mut self.rng).map_err(Message::from)?;
        let text = message("discourse-roll").arg("count", value);
        self.present_roll(4, value, text.clone());
        self.say(text);
        Ok(())
    }
    /// Every discourse card is played independently and spends one action.
    pub fn encounter_play(&mut self, card_index: usize, modifiers: &[usize]) -> ActionResult {
        let Phase::Encounter(enc) = &self.phase else {
            return Err(message("core-encounter-error-you-are-not-in-an-encounter"));
        };
        if !modifiers.is_empty() {
            return Err(message("discourse-separate-cards"));
        }
        if card_index < enc.locked_slots() {
            return Err(message("discourse-impounded"));
        }
        let Some(id) = self.hand.get(card_index).cloned() else {
            return Err(message("core-encounter-error-invalid-card-choice"));
        };
        if enc.cards_left == 0 {
            return Err(message("discourse-roll-first"));
        }
        let card = self.data.cards[&id].battle;
        let Phase::Encounter(mut enc) = std::mem::replace(&mut self.phase, Phase::Node) else {
            unreachable!()
        };
        // Validated content guarantees this cannot fail after taking the phase.
        let result = match enc.play_recorded(Side::Player, card) {
            Ok(result) => result,
            Err(error) => {
                self.phase = Phase::Encounter(enc);
                return Err(error.into());
            }
        };
        self.discard_from_hand(&[card_index]);
        self.record_battle(&enc, id, false, card, result);
        if enc.standing() == Standing::Won {
            self.end_encounter(enc, EncounterResult::Won);
        } else {
            self.phase = Phase::Encounter(enc);
        }
        self.settle();
        Ok(())
    }
    /// Finish the player's turn, then execute the already visible enemy response.
    pub fn encounter_pass(&mut self) -> ActionResult {
        if !matches!(self.phase, Phase::Encounter(_)) {
            return Err(message("core-encounter-error-you-are-not-in-an-encounter"));
        }
        let Phase::Encounter(mut enc) = std::mem::replace(&mut self.phase, Phase::Node) else {
            unreachable!()
        };
        enc.begin_enemy_turn();
        for id in enc.enemy_plan.clone() {
            let card = self.data.enemy_cards[&id].battle;
            let result = enc
                .play_recorded(Side::Enemy, card)
                .expect("validated enemy plan and allowance");
            let index = enc
                .enemy_hand
                .iter()
                .position(|candidate| candidate == &id)
                .expect("planned card in hand");
            enc.enemy_hand.remove(index);
            enc.enemy_pile.discard.push(id.clone());
            self.record_battle(&enc, id, true, card, result);
            if enc.standing() == Standing::Lost {
                self.end_encounter(enc, EncounterResult::Lost);
                self.settle();
                return Ok(());
            }
        }
        enc.prepare_round(&mut self.rng);
        self.prepare_enemy(&mut enc);
        while self.hand.len() < self.data.config.encounter_refill && self.draw_card() {}
        self.phase = Phase::Encounter(enc);
        self.settle();
        Ok(())
    }
    pub fn encounter_flee(&mut self) -> ActionResult {
        if !matches!(self.phase, Phase::Encounter(_)) {
            return Err(message("core-encounter-error-you-are-not-in-an-encounter"));
        }
        let Phase::Encounter(enc) = std::mem::replace(&mut self.phase, Phase::Node) else {
            unreachable!()
        };
        self.battle_feedback.push(BattleExchange {
            enemy: enc.enemy.clone(),
            play: None,
            card: None,
            success: None,
            roll_sequence: None,
            result: None,
            changes: Vec::new(),
            opponent: false,
            detail: message("core-encounter-you-run"),
            kind: None,
        });
        self.end_encounter(enc, EncounterResult::Fled);
        self.settle();
        Ok(())
    }
    pub(crate) fn start_encounter(&mut self, enemy_id: &str, context: Context, source: Source) {
        let data = Arc::clone(&self.data);
        let enemy = &data.enemies[enemy_id];
        let profile = data.battle_profile(self.map_index);
        let deck = profile.enemy_deck(enemy);
        let mut fight = ht_battle::Fight::start(
            enemy_id,
            profile.resolve(enemy),
            data.config.battle_composure,
            deck.clone(),
            &mut self.rng,
        );
        fight.passive = enemy.passive;
        fight.pressure = profile.pressure_for(enemy);
        fight.prepare_round(&mut self.rng);
        if profile.course_perk {
            self.deck_style.apply_perk(&mut fight);
        }
        self.say(
            message("core-encounter-")
                .arg("v0", content("enemy", &enemy.id, "name", &enemy.name))
                .arg("v1", content("enemy", &enemy.id, "text", &enemy.text)),
        );
        while self.hand.len() < data.config.encounter_refill && self.draw_card() {}
        let mut enc = Encounter {
            fight,
            season: Some(profile.season),
            context,
            source,
            enemy_hand: Vec::new(),
            enemy_plan: Vec::new(),
            enemy_pile: Pile::new(deck, &mut self.rng),
        };
        self.prepare_enemy(&mut enc);
        self.phase = Phase::Encounter(enc);
    }
    fn prepare_enemy(&mut self, enc: &mut Encounter) {
        while enc.enemy_hand.len() < 5 {
            let Some(id) = enc.enemy_pile.draw(&mut self.rng) else {
                break;
            };
            enc.enemy_hand.push(id);
        }
        enc.enemy_plan = enemy_plan(&self.data, &enc.fight, &enc.enemy_hand);
        self.announce_intent(enc);
    }
    pub(crate) fn announce_intent(&mut self, enc: &Encounter) {
        self.say(message("discourse-enemy-plan").arg("count", enc.enemy_plan.len()));
    }
    pub(crate) fn end_encounter(&mut self, enc: Encounter, result: EncounterResult) {
        let data = Arc::clone(&self.data);
        if enc.context == Context::Practice {
            if let Some(event) = self.battle_feedback.last_mut() {
                event.result = Some(result);
            }
            // The caller already took the encounter out of the phase.
            return;
        }
        let enemy = &data.enemies[&enc.enemy];
        let before = self.student.clone();
        match result {
            EncounterResult::Won => {
                self.say(
                    message("core-encounter-you-beat")
                        .arg("v0", content("enemy", &enemy.id, "name", &enemy.name)),
                );
                // A brawl on the way pays little and does not fill up the deck.
                let street = matches!(enc.source, Source::Street)
                    .then_some(data.street.as_ref())
                    .flatten();
                self.apply_effects(street.map_or(&enemy.win, |street| &street.win), None);
                if let Source::Action(on_win) = &enc.source {
                    self.apply_effects(on_win, None);
                }
                if street.is_none()
                    && let Some(r) = self.rng.pick(&enemy.rewards).cloned()
                {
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
            // Someone in the way costs nerves, not the turn, unless you run.
            Context::Arrival
                if result == EncounterResult::Won
                    || (matches!(enc.source, Source::Street)
                        && result == EncounterResult::Lost) =>
            {
                self.phase = Phase::Node
            }
            Context::Arrival | Context::NodeAction => self.system_turn(),
            Context::SystemTurn => self.start_round(),
            Context::Practice => unreachable!("practice stops before campaign effects"),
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
mod discourse_tests {
    use super::*;
    fn game() -> Game {
        let data = Arc::new(
            GameData::load(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/data")).unwrap(),
        );
        let mut g = Game::new(data, 1867);
        g.start_encounter("landlord", Context::NodeAction, Source::Action(vec![]));
        g
    }
    #[test]
    fn chapter_progress_drives_the_same_fights_as_practice() {
        let data = game().data;
        for style in DeckStyle::ALL {
            let mut campaign = Game::new_with_deck(data.clone(), 42, None, style).unwrap();
            for season in BattleSeason::ALL {
                let profile = data.battle_profile(campaign.map_index);
                assert_eq!(profile.season, season);
                let practice =
                    Game::practice_in_season(data.clone(), 42, "landlord", style, season).unwrap();
                let Phase::Encounter(ref expected) = practice.phase else {
                    panic!()
                };
                let mut copy = campaign.clone();
                copy.start_encounter("landlord", Context::Arrival, Source::Action(vec![]));
                let Phase::Encounter(ref active) = copy.phase else {
                    panic!()
                };
                assert_eq!(active.season, Some(season));
                assert_eq!(active.initial_resolve, expected.initial_resolve);
                assert_eq!(active.pressure, expected.pressure);
                assert_eq!(active.player_state, expected.player_state);
                assert_eq!(active.cards_left, 3);
                assert!(!active.opening_locked);
                if season == BattleSeason::Autumn {
                    break;
                }
                campaign.phase = Phase::Node;
                campaign.position = campaign.map().exit.clone();
                campaign.student.ects = 60;
                campaign.student.housing = data.config.housing.len() - 1;
                let exit = campaign
                    .node_options()
                    .iter()
                    .position(|o| matches!(o.kind, NodeOptionKind::Exit))
                    .unwrap();
                campaign.choose_option(exit).unwrap();
                let Phase::Draft { choices } = &campaign.phase else {
                    panic!()
                };
                let featured = &profile.draft[style.course()];
                let slot = choices.iter().position(|id| id == featured).unwrap();
                campaign.choose_draft(slot).unwrap();
            }
        }
    }

    #[test]
    fn all_seasons_preserve_student_deals_and_the_advertised_reply() {
        let data = game().data;
        for id in data.enemies.keys() {
            let base = Game::practice_battle(data.clone(), 1867, id).unwrap();
            for season in BattleSeason::ALL {
                let mut g =
                    Game::practice_in_season(data.clone(), 1867, id, DeckStyle::Mixed, season)
                        .unwrap();
                assert_eq!(g.hand, base.hand);
                let Phase::Encounter(e) = &g.phase else {
                    panic!()
                };
                assert!(e.enemy_plan.len() >= e.pressure.minimum_reply as usize);
                let plan = e.enemy_plan.clone();
                let forecast = e.incoming_damage(plan.iter().map(|id| data.enemy_cards[id].battle));
                g.encounter_pass().unwrap();
                let events = g.drain_battle_feedback();
                let damage: i32 = events
                    .iter()
                    .filter_map(|e| e.play.as_ref())
                    .map(|p| p.result.damage)
                    .sum();
                assert_eq!(damage, forecast, "{id} {season:?}");
            }
        }
    }

    #[test]
    fn police_hold_exactly_one_card_for_a_round_and_preserve_it_on_save() {
        let mut game = Game::practice_battle(game().data, 42, "police").unwrap();
        game.encounter_pass().unwrap();
        let held = game.hand[0].clone();
        assert!(game.encounter_play(0, &[]).is_err());
        game.encounter_play(1, &[]).unwrap();
        let mut restored = game.snapshot().unwrap().restore(game.data.clone()).unwrap();
        assert_eq!(restored.hand[0], held);
        assert!(restored.encounter_play(0, &[]).is_err());
        restored.encounter_pass().unwrap();
        restored.encounter_play(0, &[]).unwrap();
    }

    #[test]
    fn practice_supports_every_opponent_and_ends_without_advancing_the_world() {
        let data = game().data;
        assert!(Game::practice_battle(data.clone(), 42, "unknown").is_err());
        for id in data.enemies.keys() {
            let mut g = Game::practice_battle(data.clone(), 42, id).unwrap();
            assert!(matches!(&g.phase,Phase::Encounter(e) if &e.enemy == id && e.cards_left == 3));
            let round = g.round;
            g.encounter_flee().unwrap();
            assert_eq!(round, g.round);
            assert!(matches!(g.phase, Phase::Node));
            assert_eq!(
                g.drain_battle_feedback().last().unwrap().result,
                Some(EncounterResult::Fled)
            );
        }
    }
    #[test]
    fn play_allows_an_opening_d4_and_each_card_spends_one_allowance() {
        let mut g = game();
        g.hand = vec!["ask_nicely".into(); 5];
        let mut safe = g.clone();
        safe.encounter_play(0, &[]).unwrap();
        assert!(safe.encounter_roll().is_err());
        assert!(matches!(&safe.phase,Phase::Encounter(e) if e.cards_left==2));
        g.encounter_roll().unwrap();
        let allowance = if let Phase::Encounter(e) = &g.phase {
            e.cards_left
        } else {
            panic!()
        };
        assert_eq!(g.dice_roll.as_ref().unwrap().sides, 4);
        assert!(g.encounter_roll().is_err());
        assert!(g.encounter_play(0, &[1]).is_err());
        for _ in 0..allowance {
            g.encounter_play(0, &[]).unwrap();
        }
        assert!(g.encounter_play(0, &[]).is_err());
        assert!(matches!(&g.phase,Phase::Encounter(e) if e.round==1 && e.cards_left==0));
        g.encounter_pass().unwrap();
        assert!(
            matches!(&g.phase,Phase::Encounter(e) if e.round==2 && e.cards_left==3 && e.opening_locked)
        );
    }
    #[test]
    fn enemy_response_uses_its_deck_and_composure_instead_of_student_resources() {
        let mut g = game();
        let student = g.student.clone();
        let Phase::Encounter(e) = &g.phase else {
            panic!()
        };
        let plan = e.enemy_plan.clone();
        g.encounter_pass().unwrap();
        let events = g.drain_battle_feedback();
        assert_eq!(events.len(), plan.len());
        assert!(events.iter().all(|e| e.opponent));
        assert_eq!(g.student.money, student.money);
        assert_eq!(g.student.social, student.social);
        let save = g.snapshot().unwrap();
        let mut loaded = save.restore(g.data.clone()).unwrap();
        assert!(loaded.drain_battle_feedback().is_empty());
        let mut a = g;
        for _ in 0..10 {
            crate::bot::smart_step(&mut a, &mut Rng::new(42));
            crate::bot::smart_step(&mut loaded, &mut Rng::new(42));
        }
        assert_eq!(
            serde_json::to_vec(&a.snapshot().unwrap()).unwrap(),
            serde_json::to_vec(&loaded.snapshot().unwrap()).unwrap()
        );
    }
    #[test]
    fn a_finishing_attack_keeps_actual_damage_and_victory_feedback() {
        let mut g = game();
        g.hand = vec!["office_hours".into()];
        if let Phase::Encounter(e) = &mut g.phase {
            e.resolve = 1;
        }
        g.encounter_roll().unwrap();
        g.encounter_play(0, &[]).unwrap();
        let events = g.drain_battle_feedback();
        assert_eq!(events[0].result, Some(EncounterResult::Won));
        assert!(events[0].changes.contains(&BattleChange {
            stat: BattleStat::Resolve,
            amount: -1
        }));
    }
    #[test]
    fn passing_outside_battle_preserves_the_current_phase() {
        let mut g = game();
        g.phase = Phase::Move { steps: 3 };
        assert!(g.encounter_pass().is_err());
        assert!(matches!(g.phase, Phase::Move { steps: 3 }));
    }
}
