//! The flow of a round: upkeep, arriving at a node, the System's turn.

use super::*;

impl Game {
    pub(crate) fn start_round(&mut self) {
        if self.pending_end.is_some() {
            return;
        }
        self.round += 1;
        self.deals = 0;
        let data = Arc::clone(&self.data);
        let cfg = &data.config;
        if self.round > cfg.deadline_rounds {
            self.say(message("core-turn-you-ran-out-of-time"));
            self.set_end(EndingCause::GaveUp);
            return;
        }
        let season = self.season().clone();
        // The last season lasts until the deadline: announce each season once.
        let new_season = (self.round - 1).is_multiple_of(cfg.season_length)
            && ((self.round - 1) / cfg.season_length) < data.seasons.len() as u32;
        if new_season {
            self.say(
                message("core-banner-major")
                    .arg("title", content("season", &season.id, "name", &season.name)),
            );
            self.say(content("season", &season.id, "text", &season.text));
            if self.round == 1 {
                let map = self.map();
                let title = content("chapter", &map.id, "name", &map.name);
                let intro = content("chapter", &map.id, "intro", &map.intro);
                self.say_chapter(title, intro);
            }
        }
        self.say(message("core-turn-round").arg("v0", self.round));

        let tier = self.housing().clone();
        if self.round > 1 && !tier.no_draw {
            self.draw_card();
        }
        if self.round.is_multiple_of(cfg.rent_interval) && cfg.allowance > 0 {
            self.say(message("config-allowance-text").fallback(&cfg.allowance_text));
            self.apply_effects(
                &[Effect::Money {
                    amount: cfg.allowance,
                }],
                None,
            );
        }
        if self.round.is_multiple_of(cfg.rent_interval) {
            let (rent, debt) = self.rent_day(&season, self.student.money);
            if rent > 0 {
                self.say(message("core-turn-rent-is-due").arg("amount", rent));
            }
            if debt > 0 {
                self.say(message("core-turn-debt-is-due").arg("amount", debt));
                self.student.debt -= debt;
            }
            if rent + debt > 0 {
                self.apply_effects(&[Effect::Money { amount: -rent - debt }], None);
            }
        }
        // Rent may just have evicted the student: upkeep is for where they live now.
        let tier = self.housing().clone();
        if !tier.per_round.is_empty() {
            self.say(
                message("core-turn-living-on-the")
                    .arg("v0", content("housing", &tier.id, "name", &tier.name)),
            );
            self.apply_effects(&tier.per_round, None);
        }
        if let Some(p) = &season.periodic
            && self.round.is_multiple_of(p.every)
        {
            self.say(content("season", &season.id, "periodic", &p.text));
            self.apply_effects(&p.effects, None);
        }
        let round = self.round;
        self.laws.retain(|_, l| l.expires > round);

        self.update_social_condition();
        let s = &mut self.student;
        if s.depressed {
            s.depressed_rounds += 1;
            if s.depressed_rounds >= cfg.burnout_rounds {
                self.set_end(EndingCause::Burnout);
            }
        }
        if self.pending_end.is_none() {
            self.phase = Phase::Bus;
        }
    }

    pub(crate) fn arrive(&mut self) {
        let data = Arc::clone(&self.data);
        self.say(message("core-turn-you-arrive-at").arg(
            "v0",
            content(
                "place",
                &self.position,
                "name",
                self.node_name(&self.position),
            ),
        ));
        if let Some(active) = self.laws.get(&self.position) {
            let law = &data.laws[&active.law];
            self.say(
                message("core-turn-new-law-here")
                    .arg("v0", content("law", &law.id, "name", &law.name))
                    .arg("v1", content("law", &law.id, "text", &law.text)),
            );
            self.apply_effects(&law.on_enter, None);
            if self.pending_end.is_some() {
                return;
            }
        }
        if self.police == self.position && self.police_cooldown == 0 {
            self.quiet = 0;
            self.start_encounter(&data.config.police_enemy, Context::Arrival, Source::Police);
        } else if let Some(e) = self.node_enemies.get(&self.position).cloned() {
            self.quiet = 0;
            let src = Source::NodeEnemy(self.position.clone());
            self.start_encounter(&e, Context::Arrival, src);
        } else if let Some(e) = self.street_enemy() {
            match self.street_pair(&e) {
                Some(pair) => self.start_pair(&pair, Context::Arrival, Source::Street),
                None => self.start_encounter(&e, Context::Arrival, Source::Street),
            }
        } else {
            self.phase = Phase::Node;
        }
    }

    /// Whoever gets in the way here now. Quiet arrivals raise the odds.
    fn street_enemy(&mut self) -> Option<String> {
        let data = Arc::clone(&self.data);
        let street = data.street.as_ref()?;
        let chance = street.chance(&self.map().id, self.quiet);
        if chance == 0 || !self.rng.chance(chance) {
            self.quiet += 1;
            return None;
        }
        let node = self.map().node(&self.position)?;
        let enemies = street.enemies(&node.id, &node.kind, &self.season().id);
        let enemy = *self.rng.pick(&enemies)?;
        // Never redraw a different opponent when the selected one stays away.
        if let Some(&percent) = street.appearance.get(enemy)
            && percent < 100
            && !self.rng.chance(percent)
        {
            self.quiet += 1;
            return None;
        }
        self.quiet = 0;
        Some(enemy.clone())
    }

    pub(crate) fn system_turn(&mut self) {
        if self.pending_end.is_some() {
            return;
        }
        let data = Arc::clone(&self.data);
        let cfg = &data.config;
        self.say(message("core-turn-the-system-s-turn"));

        if self.system_hand.len() < cfg.system_hand_max
            && let Some(c) = self.system_modifiers.draw(&mut self.rng)
        {
            self.system_hand.push(c);
        }

        // Draw until a card fits the season; out-of-season cards are
        // discarded and come back after the next shuffle.
        let season = self.season().id.clone();
        let mut drawn = None;
        for _ in 0..data.system_cards.len() {
            let Some(id) = self.system_events.draw(&mut self.rng) else {
                break;
            };
            if data.system_cards[&id].in_season(&season) {
                drawn = Some(id);
                break;
            }
            self.system_events.discard.push(id);
        }
        if let Some(id) = drawn {
            let card = &data.system_cards[&id];
            self.say(
                message("core-turn-the-system-plays")
                    .arg("v0", content("system", &card.id, "name", &card.name))
                    .arg("v1", content("system", &card.id, "text", &card.text)),
            );
            self.apply_effects(&card.effects, None);
            self.system_events.discard.push(id);
            if self.pending_end.is_some() {
                return;
            }
        }

        // The Politician wanders and passes a law wherever they stop.
        for _ in 0..self.rng.die(6) {
            let next = self
                .rng
                .pick(data.maps[self.map_index].neighbours(&self.politician))
                .cloned();
            if let Some(n) = next {
                self.politician = n;
            }
        }
        let laws: Vec<&String> = data.laws.keys().collect();
        if let Some(law) = self.rng.pick(&laws) {
            let l = &data.laws[*law];
            let msg = message("core-turn-the-politician-passes-a-law-at")
                .arg("node-id", self.politician.as_str())
                .arg(
                    "v0",
                    content(
                        "place",
                        &self.politician,
                        "name",
                        self.node_name(&self.politician),
                    ),
                )
                .arg("v1", content("law", &l.id, "name", &l.name))
                .arg("v2", content("law", &l.id, "text", &l.text));
            self.say(msg);
            self.laws.insert(
                self.politician.clone(),
                ActiveLaw {
                    law: (*law).clone(),
                    expires: self.round + cfg.law_duration,
                },
            );
        }

        // The Police follow the shortest path toward the student.
        // While they rest after a fight they neither move nor arrest, even if
        // the student is standing at the station they went back to.
        let resting = self.police_cooldown > 0;
        let steps = if resting {
            self.police_cooldown -= 1;
            0
        } else {
            self.rng.die(cfg.police_die)
        };
        // One step is one street edge, so the chase uses edge hops: walking
        // points are too coarse to always offer a closer neighbour.
        let dist = self.map().hops(&self.position);
        for _ in 0..steps {
            if self.police == self.position {
                break;
            }
            let here = dist.get(&self.police).copied().unwrap_or(u32::MAX);
            let next = self
                .map()
                .neighbours(&self.police)
                .iter()
                .filter(|n| dist.get(*n).is_some_and(|d| *d < here))
                .min()
                .cloned();
            match next {
                Some(n) => self.police = n,
                None => break,
            }
        }
        if self.police == self.position && !resting {
            self.say(message("core-turn-the-police-found-you"));
            self.start_encounter(&cfg.police_enemy, Context::SystemTurn, Source::Police);
            return;
        }
        let msg = message("core-turn-the-police-are-at")
            .arg("node-id", self.police.as_str())
            .arg(
                "v0",
                content("place", &self.police, "name", self.node_name(&self.police)),
            );
        self.say(msg);
        self.start_round();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at_station(cooldown: u32) -> Game {
        let mut data =
            GameData::load(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/data")).unwrap();
        data.street = None;
        let mut game = Game::new(Arc::new(data), 1867);
        game.position = game.map().police_start.clone();
        game.police = game.position.clone();
        game.police_cooldown = cooldown;
        game.node_enemies.remove(&game.position);
        game.phase = Phase::Move { steps: 0 };
        game
    }

    #[test]
    fn arrival_only_starts_a_patrol_encounter_after_cooldown_expires() {
        let mut resting = at_station(2);
        resting.travel(&resting.position.clone()).unwrap();
        assert!(matches!(resting.phase, Phase::Node));
        assert_eq!(
            resting.police_cooldown, 2,
            "arrival must not consume resting rounds"
        );

        let mut active = at_station(0);
        active.travel(&active.position.clone()).unwrap();
        assert!(
            matches!(&active.phase, Phase::Encounter(enc) if matches!(enc.source, Source::Police))
        );
    }

    #[test]
    fn resting_patrol_does_not_suppress_a_location_enemy() {
        let mut game = at_station(2);
        game.node_enemies
            .insert(game.position.clone(), "landlord".into());
        game.travel(&game.position.clone()).unwrap();
        assert!(matches!(&game.phase, Phase::Encounter(enc)
            if enc.enemy == "landlord" && matches!(&enc.source, Source::NodeEnemy(node) if node == &game.position)));
        assert_eq!(game.police_cooldown, 2);
    }

    #[test]
    fn the_street_pool_combines_local_landmarks_venue_and_season() {
        let data = GameData::load(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/data")).unwrap();
        let street = data.street.as_ref().unwrap();
        let map = &data.maps[0];
        let pool = |id: &str| {
            let node = map.node(id).unwrap();
            street.enemies(&node.id, &node.kind, "summer")
        };
        for node in &map.nodes {
            assert_eq!(
                pool(&node.id).iter().any(|id| *id == "gare_dealer"),
                matches!(node.id.as_str(), "gare" | "rue_strasbourg")
            );
        }
        assert!(pool("hamilius").iter().any(|id| *id == "pickpocket"));
        assert!(pool("grand_rue").iter().any(|id| *id == "fake_collector"));
        assert!(pool("limpertsberg").iter().any(|id| *id == "petition_scammer"));
        let winter = street.enemies("place_armes", "restaurant", "winter");
        for name in ["beggar", "petition_scammer", "christmas_vendor"] {
            assert!(winter.iter().any(|id| *id == name));
        }
    }

    #[test]
    fn a_missed_appearance_leaves_a_quiet_stop_even_when_the_venue_has_one_enemy() {
        let mut data =
            GameData::load(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/data")).unwrap();
        let street = data.street.as_mut().unwrap();
        street.appearance.insert("campaigner".into(), 0);
        street.appearance.insert("gare_dealer".into(), 0);
        let mut game = Game::new(Arc::new(data), 1867);
        game.position = "gare_rooms".into();
        game.quiet = 1;
        game.arrive();
        assert!(matches!(game.phase, Phase::Node));
        assert_eq!(game.quiet, 2);

        // The fixed summer encounter is independent of the street roll.
        game.position = "rue_strasbourg".into();
        game.arrive();
        assert!(matches!(&game.phase, Phase::Encounter(e)
            if e.enemy == "gare_dealer" && matches!(e.source, Source::NodeEnemy(_))));
    }

    #[test]
    fn winning_on_the_street_leaves_the_viewing_for_the_landlord() {
        let mut data =
            GameData::load(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/data")).unwrap();
        data.street.as_mut().unwrap().appearance.insert("campaigner".into(), 100);
        let data = Arc::new(data);
        for kind in ["residence", "cheap_residence"] {
            let mut game = Game::new(data.clone(), 1867);
            game.position = game
                .map()
                .nodes
                .iter()
                .find(|node| node.kind == kind)
                .unwrap()
                .id
                .clone();
            game.quiet = 1;
            game.arrive();
            let Phase::Encounter(street) = std::mem::replace(&mut game.phase, Phase::Node) else {
                panic!("expected a canvasser")
            };
            assert_eq!(street.enemy, "campaigner");
            assert!(matches!(street.source, Source::Street));
            game.end_encounter(street, EncounterResult::Won);
            assert!(!game.objective_met());
            game.choose_option(0).unwrap();
            let Phase::Encounter(viewing) = std::mem::replace(&mut game.phase, Phase::Node) else {
                panic!("expected a viewing")
            };
            assert_eq!(viewing.enemy, "landlord");
            game.end_encounter(viewing, EncounterResult::Won);
            assert!(game.objective_met());
        }
    }

    /// Someone certain to be in the way at the station.
    fn stopped_on_the_street() -> Game {
        let mut game = at_station(2);
        let data = Arc::make_mut(&mut game.data);
        data.street = Some(
            serde_json::from_value(serde_json::json!({
                "odds": { "summer": [0, 100] },
                "win": [{ "type": "social", "amount": 1 }],
                "places": {},
                "anywhere": ["aggressive_drunk"]
            }))
            .unwrap(),
        );
        let here = game.position.clone();
        game.travel(&here).unwrap();
        assert!(
            matches!(game.phase, Phase::Node),
            "the first arrival is quiet"
        );
        game.phase = Phase::Move { steps: 0 };
        game.travel(&here).unwrap();
        game
    }

    #[test]
    fn a_street_fight_keeps_the_turn_and_gives_no_card() {
        for result in [EncounterResult::Won, EncounterResult::Lost] {
            let mut game = stopped_on_the_street();
            let (round, cards) = (game.round, game.owned_cards().len());
            let social = game.student.social;
            let Phase::Encounter(enc) = std::mem::replace(&mut game.phase, Phase::Node) else {
                panic!("nobody got in the way")
            };
            assert!(matches!(enc.source, Source::Street));
            game.end_encounter(enc, result);
            assert!(matches!(game.phase, Phase::Node));
            assert_eq!((game.round, game.quiet), (round, 0));
            assert_eq!(game.owned_cards().len(), cards);
            let change = if result == EncounterResult::Won {
                1
            } else {
                -1
            };
            assert_eq!(game.student.social, social + change);
        }
    }

    #[test]
    fn running_from_a_street_fight_costs_the_turn() {
        let mut game = stopped_on_the_street();
        let round = game.round;
        game.encounter_flee().unwrap();
        assert!(!matches!(&game.phase, Phase::Node));
        assert!(game.round > round || matches!(game.phase, Phase::Encounter(_)));
    }
}
