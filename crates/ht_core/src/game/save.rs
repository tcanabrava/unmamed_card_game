//! Versioned complete game snapshots, including RNG and private deck state.
use super::*;
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GameSave {
    version: u32,
    difficulty: String,
    signature: String,
    state: GameSnapshot,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct GameSnapshot {
    seed: u64,
    travel_mode: TravelMode,
    #[serde(default)]
    dice_roll: Option<DiceRoll>,
    #[serde(default)]
    nationality: Option<Nationality>,
    #[serde(default)]
    deck_style: DeckStyle,
    #[serde(default)]
    look: Look,
    #[serde(default = "completed_story")]
    story_page: u8,
    #[serde(default)]
    story_seen: u32,
    rng: Rng,
    round: u32,
    map_index: usize,
    position: String,
    previous: String,
    student: Student,
    hand: Vec<String>,
    deck: Pile,
    #[serde(default)]
    sold: Vec<Sold>,
    #[serde(default)]
    quiet: u32,
    #[serde(default)]
    deals: u32,
    #[serde(default)]
    cards_removed: u32,
    #[serde(default)]
    deck_peek: Vec<String>,
    node_enemies: BTreeMap<String, String>,
    police: String,
    police_cooldown: u32,
    politician: String,
    laws: BTreeMap<String, ActiveLaw>,
    system_events: Pile,
    system_modifiers: Pile,
    system_hand: Vec<String>,
    memories: Vec<Memory>,
    phase: Phase,
    log: Vec<Message>,
    pending_end: Option<EndingCause>,
}
fn completed_story() -> u8 {
    3
}
/// Hash the current content, including edits made through GameData's public fields.
/// Callers taking many snapshots of fixed data can reuse this result with
/// `snapshot_with_signature`; mutable content must not retain a cached signature.
pub fn data_signature(data: &GameData) -> Result<String, String> {
    let bytes = serde_json::to_vec(data).map_err(|e| e.to_string())?;
    let mut hash = blake3::Hasher::new();
    hash.update(&bytes);
    hash.update(NATIONALITIES_JSON.as_bytes());
    Ok(hash.finalize().to_hex().to_string())
}
impl Game {
    pub fn snapshot(&self) -> Result<GameSave, String> {
        Ok(self.snapshot_with_signature(&data_signature(&self.data)?))
    }
    pub fn snapshot_with_signature(&self, signature: &str) -> GameSave {
        let game = self.clone();
        GameSave {
            version: 12,
            difficulty: self.data.difficulty.clone(),
            signature: signature.into(),
            state: GameSnapshot {
                seed: game.seed,
                travel_mode: game.travel_mode,
                dice_roll: game.dice_roll,
                nationality: game.nationality,
                deck_style: game.deck_style,
                look: game.look,
                story_page: game.story_page,
                story_seen: game.story_seen,
                rng: game.rng,
                round: game.round,
                map_index: game.map_index,
                position: game.position,
                previous: game.previous,
                student: game.student,
                hand: game.hand,
                deck: game.deck,
                sold: game.sold,
                quiet: game.quiet,
                deals: game.deals,
                cards_removed: game.cards_removed,
                deck_peek: game.deck_peek,
                node_enemies: game.node_enemies,
                police: game.police,
                police_cooldown: game.police_cooldown,
                politician: game.politician,
                laws: game.laws,
                system_events: game.system_events,
                system_modifiers: game.system_modifiers,
                system_hand: game.system_hand,
                memories: game.memories,
                phase: game.phase,
                log: game.log,
                pending_end: game.pending_end,
            },
        }
    }
}
impl GameSave {
    pub fn difficulty(&self) -> &str {
        &self.difficulty
    }
    pub fn round(&self) -> u32 {
        self.state.round
    }
    pub fn restore(self, data: Arc<GameData>) -> Result<Game, String> {
        if !matches!(self.version, 2..=12) {
            return Err("Unsupported saved-game version.".into());
        }
        let signature = if self.version < 12 {
            // Reconstruct only the missing tables. Still reject any change
            // to a map, card or action that was already present in this save.
            let mut legacy = (*data).clone();
            legacy.garments = None;
            if self.version < 10 {
                legacy.pairs = None;
            }
            if self.version < 9 {
                legacy.injuries = None;
            }
            if self.version < 8 {
                legacy.bosses = None;
            }
            if self.version < 7 {
                legacy.street = None;
            }
            if self.version < 6 {
                legacy.rarities = None;
                for card in legacy.cards.values_mut() {
                    card.rarity = Rarity::Common;
                }
            }
            if self.version < 5 {
                legacy.stores = None;
            }
            if self.version < 4 {
                for node in legacy.node_types.values_mut() {
                    node.actions.retain(|action| action.rotates_with.is_none());
                }
            }
            if self.version == 2 {
                legacy.battle_seasons.clear();
            }
            data_signature(&legacy)?
        } else {
            data_signature(&data)?
        };
        if self.difficulty != data.difficulty || self.signature != signature {
            return Err(
                "Saved game uses different rules or map data. Load the same data set and build."
                    .into(),
            );
        }
        self.state.validate(&data)?;
        let state = self.state;
        let mut game = Game {
            data,
            seed: state.seed,
            travel_mode: state.travel_mode,
            dice_roll: state.dice_roll,
            battle_feedback: Vec::new(),
            nationality: state.nationality,
            deck_style: state.deck_style,
            look: state.look,
            story_page: state.story_page,
            story_seen: state.story_seen,
            rng: state.rng,
            round: state.round,
            map_index: state.map_index,
            position: state.position,
            previous: state.previous,
            student: state.student,
            hand: state.hand,
            deck: state.deck,
            sold: state.sold,
            quiet: state.quiet,
            deals: state.deals,
            cards_removed: state.cards_removed,
            deck_peek: state.deck_peek,
            node_enemies: state.node_enemies,
            police: state.police,
            police_cooldown: state.police_cooldown,
            politician: state.politician,
            laws: state.laws,
            system_events: state.system_events,
            system_modifiers: state.system_modifiers,
            system_hand: state.system_hand,
            memories: state.memories,
            phase: state.phase,
            log: state.log,
            pending_end: state.pending_end,
        };
        // Earlier saves could be between reaching the target and the next upkeep.
        if !game.is_over() {
            game.update_social_condition();
        }
        Ok(game)
    }
}
impl Encounter {
    fn validate(&self, data: &GameData, chapter: usize) -> Result<(), String> {
        let bad = || "Invalid saved-game state.".to_string();
        let e = self;
        if !data.enemies.contains_key(&e.enemy)
            || e.deck().is_empty()
            || e.deck().iter().any(|id| !data.enemy_cards.contains_key(id))
            || e.resolve <= 0
            || e.patience <= 0
        {
            return Err(bad());
        }
        let enemy = &data.enemies[&e.enemy];
        let profile = data.battle_profile(chapter);
        let (resolve, pressure, mut registered) = match e.season {
            Some(season) if season == profile.season => (
                profile.resolve(enemy),
                profile.pressure_for(enemy),
                profile.enemy_deck(enemy),
            ),
            None => (
                enemy.resolve,
                ht_battle::Pressure::default(),
                enemy.deck.clone(),
            ),
            _ => return Err(bad()),
        };
        let mut second = None;
        let mut resolve = resolve;
        if matches!(e.source, Source::Boss) {
            let Some(boss) = data.boss(chapter).filter(|b| b.enemy == e.enemy)
            else {
                return Err(bad());
            };
            resolve = data.boss_resolve(boss);
            second = data.second_phase(boss);
            if let Some(second) = second
                && e.second.is_none()
                && encounter::same_cards(e.deck(), &second.deck)
            {
                registered = second.deck.clone();
            }
        }
        // Also for the survivor, who keeps the smaller health and the anger.
        let paired = e.anger > 0;
        if paired {
            if data.pair_of(&e.enemy).is_none()
                || data.pairs.as_ref().is_none_or(|p| p.anger != e.anger)
            {
                return Err(bad());
            }
            resolve = data.pair_resolve(profile, enemy);
        }
        if e.second.is_some_and(|wind| Some(wind) != second.map(|s| s.wind())) {
            return Err(bad());
        }
        if e.pressure != pressure
            || (!paired && e.enemy_cards_left < pressure.minimum_reply)
            || e.initial_resolve != resolve
            || e.initial_resolve < e.resolve
            || e.cards_left > 4
            || !(1..=4).contains(&e.enemy_cards_left)
            || e.round == 0
            || (!e.opening_locked && (e.round != 1 || e.cards_left != 3))
            || (e.round > 1 && e.cards_left > 3)
            || e.enemy_plan.len() > e.enemy_cards_left as usize
            || [&e.player_state, &e.enemy_state].iter().any(|s| {
                !(0..=3).contains(&s.files)
                    || !(0..=2).contains(&s.allies)
                    || !(0..=4).contains(&s.debt)
                    || s.actions_used > 4
                    || s.attack_cards > s.actions_used
                    || (s.last_was_recover && s.actions_used == 0)
                    || s.reply_bonus != 0
                    || [s.shield, s.power, s.growth, s.temporary, s.combo, s.weak]
                        .iter()
                        .any(|v| !(0..=10_000).contains(v))
            })
        {
            return Err(bad());
        }
        let mut remaining = e.enemy_hand.clone();
        for id in &e.enemy_plan {
            let Some(index) = remaining.iter().position(|held| held == id) else {
                return Err(bad());
            };
            remaining.remove(index);
        }
        let mut actual = e
            .enemy_hand
            .iter()
            .chain(&e.enemy_pile.draw)
            .chain(&e.enemy_pile.discard)
            .cloned()
            .collect::<Vec<_>>();
        let mut expected = e.deck().to_vec();
        actual.sort();
        expected.sort();
        registered.sort();
        if actual != expected
            || expected != registered
            || e.patience > data.config.battle_composure
        {
            return Err(bad());
        }
        Ok(())
    }
}
impl GameSnapshot {
    fn validate(&self, data: &GameData) -> Result<(), String> {
        let bad = || "Invalid saved-game state.".to_string();
        if self.dice_roll.as_ref().is_some_and(|r| {
            ![4, 6, 20].contains(&r.sides) || r.value == 0 || r.value > r.sides || r.sequence == 0
        }) {
            return Err(bad());
        }
        if self.story_page > 3 || self.story_seen & !31 != 0 {
            return Err(bad());
        }
        let final_phase = matches!(self.phase, Phase::FinalExam(_) | Phase::GameOver { .. });
        if self.map_index > data.maps.len()
            || (self.map_index == data.maps.len() && !final_phase)
            || self.round == 0
            || self.round > data.config.deadline_rounds.saturating_add(1)
        {
            return Err(bad());
        }
        let map = &data.maps[self.map_index.min(data.maps.len() - 1)];
        if map.node(&self.position).is_none()
            || map.node(&self.previous).is_none()
            || map.node(&self.police).is_none()
            || map.node(&self.politician).is_none()
            || self.student.housing >= data.config.housing.len()
            || self
                .student
                .home
                .as_ref()
                .is_some_and(|id| map.node(id).is_none())
            || !(0..=20).contains(&self.student.grades)
            || !(0..=10).contains(&self.student.social)
            || self.student.ects < 0
            || self.student.rent < 0
            || self.student.debt < 0
            || !(0..=data.wounds().most).contains(&self.student.injury)
            || self.sold.iter().any(|s| !data.cards.contains_key(&s.card))
            || self.memories.is_empty()
        {
            return Err(bad());
        }
        if self.deck_peek.len() > self.deck.draw.len()
            || !self
                .deck_peek
                .iter()
                .zip(self.deck.draw.iter().rev())
                .all(|(a, b)| a == b)
        {
            return Err(bad());
        }
        if self.travel_mode == TravelMode::Transit && !map.has_transit() {
            return Err(bad());
        }
        if self.hand.len() > data.config.hand_max
            || self
                .hand
                .iter()
                .chain(&self.deck.draw)
                .chain(&self.deck.discard)
                .any(|id| !data.cards.contains_key(id))
        {
            return Err(bad());
        }
        if self
            .system_events
            .draw
            .iter()
            .chain(&self.system_events.discard)
            .any(|id| {
                !data
                    .system_cards
                    .get(id)
                    .is_some_and(|c| c.kind == SystemKind::Event)
            })
            || self
                .system_modifiers
                .draw
                .iter()
                .chain(&self.system_modifiers.discard)
                .chain(&self.system_hand)
                .any(|id| {
                    !data
                        .system_cards
                        .get(id)
                        .is_some_and(|c| c.kind == SystemKind::Modifier)
                })
        {
            return Err(bad());
        }
        if self
            .node_enemies
            .iter()
            .any(|(node, enemy)| map.node(node).is_none() || !data.enemies.contains_key(enemy))
            || self
                .laws
                .iter()
                .any(|(node, law)| map.node(node).is_none() || !data.laws.contains_key(&law.law))
        {
            return Err(bad());
        }
        match &self.phase {
            Phase::Store => {
                if !data
                    .stores
                    .as_ref()
                    .is_some_and(|s| s.at(&self.position).is_some())
                {
                    return Err(bad());
                }
            }
            Phase::Encounter(e) => {
                e.validate(data, self.map_index)?;
                if e.is_pair() || e.partner.is_some() {
                    // The other one obeys the same rules.
                    e.validate_pair(data)?;
                    let mut turned = e.clone();
                    turned.turn_around();
                    turned.validate(data, self.map_index)?;
                }
                match &e.source {
                    Source::NodeEnemy(node) if map.node(node).is_none() => return Err(bad()),
                    Source::Action(effects) => {
                        for effect in effects {
                            match effect {
                                Effect::SetHousing { tier, .. }
                                    if data.housing_index(tier).is_none() =>
                                {
                                    return Err(bad());
                                }
                                Effect::SpawnEnemy { enemy, node }
                                    if !data.enemies.contains_key(enemy)
                                        || node.as_ref().is_some_and(|n| map.node(n).is_none()) =>
                                {
                                    return Err(bad());
                                }
                                Effect::MoveTo { node } if map.node(node).is_none() => {
                                    return Err(bad());
                                }
                                _ => {}
                            }
                        }
                    }
                    _ => {}
                }
            }
            Phase::Draft { choices }
                if choices.is_empty() || choices.iter().any(|id| !data.cards.contains_key(id)) =>
            {
                return Err(bad());
            }
            Phase::FinalExam(e)
                if e.options.is_empty()
                    || e.correct >= e.options.len()
                    || e.asked.iter().any(|i| *i >= self.memories.len())
                    || e.resolve <= 0
                    || e.patience <= 0 =>
            {
                return Err(bad());
            }
            _ => {}
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn data() -> Arc<GameData> {
        Arc::new(GameData::load(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/data")).unwrap())
    }
    #[test]
    fn older_save_recovers_before_the_roll_and_still_has_its_call() {
        let data = data();
        let mut game = Game::new(data.clone(), 42);
        game.student.depressed = true;
        game.student.depressed_rounds = 4;
        game.student.social = data.config.depression_recover;
        let mut old = serde_json::to_value(game.snapshot().unwrap()).unwrap();
        old["state"]["student"]
            .as_object_mut()
            .unwrap()
            .remove("called_home");
        let save: GameSave = serde_json::from_value(old).unwrap();
        let loaded = save.restore(data).unwrap();
        assert!(!loaded.student.called_home);
        assert!(!loaded.student.depressed);
        assert_eq!(loaded.student.depressed_rounds, 0);
    }

    #[test]
    fn night_follows_the_round_and_survives_loading() {
        let data = data();
        let mut game = Game::new(data.clone(), 1867);
        assert!(!game.is_night());
        game.start_round();
        assert!(game.is_night());
        let mut loaded = game.snapshot().unwrap().restore(data).unwrap();
        assert!(loaded.is_night());
        loaded.start_round();
        assert!(!loaded.is_night());
    }

    #[test]
    fn every_phase_round_trips_and_continues_with_identical_rng_and_decks() {
        let data = data();
        let signature = data_signature(&data).unwrap();
        let base = Game::new(data.clone(), 1867);
        let mut cases = vec![base.clone()];
        let mut moving = base.clone();
        moving.roll_bus().unwrap();
        moving.set_travel_mode(TravelMode::Transit).unwrap();
        cases.push(moving);
        let mut node = base.clone();
        node.phase = Phase::Node;
        cases.push(node);
        let mut encounter = base.clone();
        encounter.start_encounter(&data.config.police_enemy, Context::Arrival, Source::Police);
        cases.push(encounter.clone());
        encounter.encounter_roll().unwrap();
        cases.push(encounter);
        let mut draft = base.clone();
        draft.phase = Phase::Draft {
            choices: data.cards.keys().take(3).cloned().collect(),
        };
        cases.push(draft);
        let mut exam = base.clone();
        exam.map_index = data.maps.len();
        exam.start_exam();
        cases.push(exam);
        let mut over = base.clone();
        over.set_end(EndingCause::Graduated);
        over.settle();
        cases.push(over);
        for mut game in cases {
            let save = game.snapshot_with_signature(&signature);
            let encoded = serde_json::to_vec(&save).unwrap();
            let mut loaded = serde_json::from_slice::<GameSave>(&encoded)
                .unwrap()
                .restore(data.clone())
                .unwrap();
            assert_eq!(
                encoded,
                serde_json::to_vec(&loaded.snapshot_with_signature(&signature)).unwrap()
            );
            assert!(loaded.map().node(&loaded.position).is_some());
            let mut a = Rng::new(99);
            let mut b = a.clone();
            for _ in 0..8 {
                let x = crate::bot::smart_step(&mut game, &mut a);
                let y = crate::bot::smart_step(&mut loaded, &mut b);
                assert_eq!(x, y);
                assert_eq!(
                    serde_json::to_vec(&game.snapshot_with_signature(&signature)).unwrap(),
                    serde_json::to_vec(&loaded.snapshot_with_signature(&signature)).unwrap()
                );
                if !x {
                    break;
                }
            }
        }
    }
    #[test]
    fn save_keeps_repeat_offences_and_accepts_the_old_attack_flag() {
        let data = data();
        let mut game = Game::new(data.clone(), 1867);
        game.start_encounter("police", Context::Arrival, Source::Action(vec![]));
        let Phase::Encounter(enc) = &mut game.phase else {
            unreachable!()
        };
        let attack = ht_battle::Card::new(ht_battle::CardKind::DoubleStrike, 1);
        for _ in 0..2 {
            enc.play(ht_battle::Side::Player, attack).unwrap();
        }
        let saved = serde_json::to_string(&game.snapshot().unwrap()).unwrap();
        let restore = |json: &str| {
            serde_json::from_str::<GameSave>(json)
                .unwrap()
                .restore(data.clone())
        };
        let Phase::Encounter(enc) = restore(&saved).unwrap().phase else {
            unreachable!()
        };
        assert_eq!(enc.first_hit_bonus(), 2);
        let old = saved
            .replace("\"attack_cards\":2", "\"attacked\":true")
            .replace(",\"last_was_recover\":false", "");
        let Phase::Encounter(enc) = restore(&old).unwrap().phase else {
            unreachable!()
        };
        assert_eq!(enc.player_state.attack_cards, 1);
        assert_eq!(enc.first_hit_bonus(), 0);
        assert!(restore(&saved.replace("\"attack_cards\":2", "\"attack_cards\":3")).is_err());
    }

    #[test]
    fn battle_restore_rejects_impossible_budgets_plans_and_card_copies() {
        let data = data();
        let mut game = Game::new(data.clone(), 1867);
        game.start_encounter("landlord", Context::Arrival, Source::Action(vec![]));
        let original = game.snapshot().unwrap();
        let mut save = original.clone();
        if let Phase::Encounter(enc) = &mut save.state.phase {
            enc.cards_left = 5;
        }
        assert!(save.restore(data.clone()).is_err());
        let mut save = original.clone();
        if let Phase::Encounter(enc) = &mut save.state.phase {
            enc.enemy_plan.push("measured_reply".into());
        }
        assert!(save.restore(data.clone()).is_err());
        let mut save = original;
        if let Phase::Encounter(enc) = &mut save.state.phase {
            enc.enemy_pile.discard.push("firm_reply".into());
        }
        assert!(save.restore(data).is_err());
    }
    #[test]
    fn signatures_and_saves_follow_in_place_content_edits() {
        let mut data = (*data()).clone();
        let original_signature = data_signature(&data).unwrap();
        data.config.allowance += 1;
        let edited_signature = data_signature(&data).unwrap();
        assert_ne!(original_signature, edited_signature);

        // A fresh copy of the same edited content must accept the run's save.
        let fresh_data = Arc::new(data.clone());
        let game = Game::new(Arc::new(data), 1867);
        let save = game.snapshot().unwrap();
        assert_eq!(save.signature, edited_signature);
        assert!(save.restore(fresh_data).is_ok());
    }

    #[test]
    fn seasonal_deal_round_trips_and_rejects_modified_rules() {
        let data = data();
        let mut game = Game::practice_in_season(
            data.clone(),
            32,
            "police",
            DeckStyle::Paperwork,
            BattleSeason::Autumn,
        )
        .unwrap();
        game.encounter_play(0, &[]).unwrap();
        let save = game.snapshot().unwrap();
        let mut loaded = save.clone().restore(data.clone()).unwrap();
        loaded.encounter_pass().unwrap();
        game.encounter_pass().unwrap();
        assert_eq!(
            serde_json::to_value(loaded.snapshot().unwrap()).unwrap(),
            serde_json::to_value(game.snapshot().unwrap()).unwrap()
        );
        let mut corrupt = save;
        let Phase::Encounter(e) = &mut corrupt.state.phase else {
            panic!()
        };
        e.pressure.deadline += 1;
        assert!(corrupt.restore(data).is_err());
    }

    #[test]
    fn version_two_keeps_an_in_progress_deal_until_the_next_encounter() {
        let data = data();
        let mut old = (*data).clone();
        before_rarity(&mut old);
        old.stores = None;
        old.battle_seasons.clear();
        old.node_types
            .get_mut("university")
            .unwrap()
            .actions
            .truncate(3);
        let mut game = Game::practice_battle(data.clone(), 1867, "landlord").unwrap();
        game.load_map(2);
        let mut save = game.snapshot_with_signature(&data_signature(&old).unwrap());
        save.version = 2;
        let Phase::Encounter(e) = &mut save.state.phase else {
            panic!()
        };
        e.season = None;
        let mut loaded = save.restore(data.clone()).unwrap();
        assert!(
            matches!(&loaded.phase, Phase::Encounter(e) if e.pressure == ht_battle::Pressure::default())
        );
        loaded.snapshot().unwrap().restore(data).unwrap();
        loaded.start_encounter("landlord", Context::Practice, Source::Action(vec![]));
        assert!(
            matches!(loaded.phase, Phase::Encounter(e) if e.season == Some(BattleSeason::Spring))
        );
    }

    #[test]
    fn version_three_keeps_the_day_and_original_cards_when_the_timetable_arrives() {
        let data = data();
        let mut old = (*data).clone();
        before_rarity(&mut old);
        old.stores = None;
        old.node_types
            .get_mut("university")
            .unwrap()
            .actions
            .truncate(3);
        let mut game = Game::new_with_deck(data.clone(), 42, None, DeckStyle::Caffeine).unwrap();
        game.round = 2;
        game.phase = Phase::Node;
        game.position = game
            .map()
            .nodes
            .iter()
            .find(|n| n.kind == "university")
            .unwrap()
            .id
            .clone();
        game.hand[0] = "luxembourgish_phrase".into();
        let mut save = game.snapshot_with_signature(&data_signature(&old).unwrap());
        save.version = 3;
        let restored = save.clone().restore(data.clone()).unwrap();
        assert_eq!(restored.hand, game.hand);
        assert_eq!(restored.node_options()[0].label, "Defend the group project");
        old.config.allowance += 1;
        save.signature = data_signature(&old).unwrap();
        assert!(save.restore(data).is_err());
    }

    /// The content of version 5 and earlier.
    fn before_rarity(data: &mut GameData) {
        data.pairs = None;
        data.garments = None;
        data.injuries = None;
        data.bosses = None;
        data.street = None;
        data.rarities = None;
        for card in data.cards.values_mut() {
            card.rarity = Rarity::Common;
        }
    }

    #[test]
    fn version_nine_gains_the_pairs() {
        let data = data();
        let mut old = (*data).clone();
        old.pairs = None;
        old.garments = None;
        let mut game = Game::new(data.clone(), 1867);
        // Even in the middle of a fight against one.
        game.start_encounter("landlord", Context::Arrival, Source::Street);
        let mut save = game.snapshot_with_signature(&data_signature(&old).unwrap());
        save.version = 9;
        let loaded = save.clone().restore(data.clone()).unwrap();
        assert!(matches!(&loaded.phase, Phase::Encounter(e) if !e.is_pair()));
        save.version = 10;
        assert!(save.restore(data).is_err());
    }

    #[test]
    fn the_look_is_saved_and_older_saves_wear_the_first_one() {
        let data = data();
        let mut game = Game::new(data.clone(), 1867);
        game.look.skin = "2".into();
        game.look.garment = "drawn_later".into();
        let save = game.snapshot().unwrap();
        assert_eq!(save.clone().restore(data.clone()).unwrap().look, game.look);
        // Exactly what a version 10 file holds.
        let mut before = (*data).clone();
        before.garments = None;
        let save = game.snapshot_with_signature(&data_signature(&before).unwrap());
        let mut old = serde_json::to_value(save).unwrap();
        old["version"] = 10.into();
        old["state"].as_object_mut().unwrap().remove("look");
        let old: GameSave = serde_json::from_value(old).unwrap();
        assert_eq!(old.restore(data).unwrap().look, Look::default());
    }

    #[test]
    fn version_eleven_gains_the_rules_for_clothes() {
        let data = data();
        let mut old = (*data).clone();
        old.garments = None;
        let mut game = Game::new(Arc::new(old.clone()), 1867);
        game.look.garment = "suit".into();
        // A fight that started before anybody minded.
        game.start_encounter("landlord", Context::Arrival, Source::Street);
        let mut save = game.snapshot_with_signature(&data_signature(&old).unwrap());
        save.version = 11;
        let mut loaded = save.clone().restore(data.clone()).unwrap();
        assert!(matches!(&loaded.phase, Phase::Encounter(e) if e.player_state.shield == 0));
        loaded.start_encounter("landlord", Context::Arrival, Source::Street);
        assert!(matches!(&loaded.phase, Phase::Encounter(e) if e.player_state.shield == 5));
        save.version = 12;
        assert!(save.restore(data).is_err());
    }

    #[test]
    fn a_pair_in_a_save_must_belong_together() {
        let data = data();
        let game = Game::practice_battle(data.clone(), 3, "police+aggressive_drunk").unwrap();
        let saved = serde_json::to_value(game.snapshot().unwrap()).unwrap();
        let load = |json: serde_json::Value| {
            serde_json::from_value::<GameSave>(json).unwrap().restore(data.clone())
        };
        assert!(load(saved.clone()).is_ok());
        let spoil = |change: &dyn Fn(&mut serde_json::Value)| {
            let mut json = saved.clone();
            change(&mut json["state"]["phase"]["Encounter"]);
            load(json).is_err()
        };
        assert!(spoil(&|e| e["fight"]["partner"]["trick"] = "shelter".into()));
        assert!(spoil(&|e| e["fight"]["partner"]["enemy"] = "politician".into()));
        assert!(spoil(&|e| e["fight"]["partner"]["resolve"] = 0.into()));
        assert!(spoil(&|e| e["fight"]["partner"]["plan"] = serde_json::json!([])));
        assert!(spoil(&|e| e["partner"]["hand"] = serde_json::json!([])));
        assert!(spoil(&|e| e["fight"]["anger"] = 0.into()));
        assert!(spoil(&|e| drop(e.as_object_mut().unwrap().remove("partner"))));
    }

    #[test]
    fn version_eight_starts_unhurt() {
        let data = data();
        let mut old = (*data).clone();
        old.pairs = None;
        old.garments = None;
        old.injuries = None;
        let game = Game::new(data.clone(), 1867);
        let mut save = game.snapshot_with_signature(&data_signature(&old).unwrap());
        save.version = 8;
        let mut json = serde_json::to_value(&save).unwrap();
        json["state"]["student"].as_object_mut().unwrap().remove("injury").unwrap();
        let save: GameSave = serde_json::from_value(json).unwrap();
        assert_eq!(save.clone().restore(data.clone()).unwrap().student.injury, 0);
        old.bosses = None;
        let mut changed = save;
        changed.signature = data_signature(&old).unwrap();
        assert!(changed.restore(data).is_err());
    }

    #[test]
    fn version_seven_gains_the_bosses() {
        let data = data();
        let mut old = (*data).clone();
        old.pairs = None;
        old.garments = None;
        old.injuries = None;
        old.bosses = None;
        let game = Game::new(data.clone(), 1867);
        let mut save = game.snapshot_with_signature(&data_signature(&old).unwrap());
        save.version = 7;
        let loaded = save.clone().restore(data.clone()).unwrap();
        assert_eq!(loaded.owned_cards(), game.owned_cards());
        old.street = None;
        save.signature = data_signature(&old).unwrap();
        assert!(save.restore(data).is_err());
    }

    #[test]
    fn version_six_starts_counting_quiet_arrivals() {
        let data = data();
        let mut old = (*data).clone();
        old.pairs = None;
        old.garments = None;
        old.injuries = None;
        old.bosses = None;
        old.street = None;
        let game = Game::new(data.clone(), 1867);
        let mut save = game.snapshot_with_signature(&data_signature(&old).unwrap());
        save.version = 6;
        let mut json = serde_json::to_value(&save).unwrap();
        json["state"]
            .as_object_mut()
            .unwrap()
            .remove("quiet")
            .unwrap();
        let save: GameSave = serde_json::from_value(json).unwrap();
        let loaded = save.clone().restore(data.clone()).unwrap();
        assert_eq!(loaded.quiet, 0);
        assert_eq!(loaded.owned_cards(), game.owned_cards());
        old.rarities = None;
        let mut changed = save;
        changed.signature = data_signature(&old).unwrap();
        assert!(changed.restore(data).is_err());
    }

    #[test]
    fn version_five_keeps_its_deals_when_cards_gain_a_rarity() {
        let data = data();
        let mut old = (*data).clone();
        before_rarity(&mut old);
        let mut game = Game::new(data.clone(), 1867);
        game.position = data.stores.as_ref().unwrap().bookshops[0].clone();
        game.phase = Phase::Store;
        game.store_buy(0).unwrap();
        let mut save = game.snapshot_with_signature(&data_signature(&old).unwrap());
        save.version = 5;
        let loaded = save.clone().restore(data.clone()).unwrap();
        assert_eq!(loaded.owned_cards(), game.owned_cards());
        assert_eq!(loaded.deals_left(), 1);
        old.stores.as_mut().unwrap().remove_price += 1;
        save.signature = data_signature(&old).unwrap();
        assert!(save.restore(data).is_err());
    }

    #[test]
    fn version_four_gains_the_stores_and_keeps_everything_else() {
        let data = data();
        let mut old = (*data).clone();
        before_rarity(&mut old);
        old.stores = None;
        let mut game = Game::new(data.clone(), 1867);
        game.position = data.stores.as_ref().unwrap().bookshops[0].clone();
        game.phase = Phase::Node;
        let mut save = game.snapshot_with_signature(&data_signature(&old).unwrap());
        // Exactly what a version 4 file holds.
        save.version = 4;
        let mut json = serde_json::to_value(&save).unwrap();
        let state = json["state"].as_object_mut().unwrap();
        for field in ["sold", "deals", "cards_removed"] {
            state.remove(field).unwrap();
        }
        state["student"].as_object_mut().unwrap().remove("debt").unwrap();
        let save: GameSave = serde_json::from_value(json).unwrap();
        let loaded = save.clone().restore(data.clone()).unwrap();
        assert_eq!((loaded.student.debt, loaded.cards_removed), (0, 0));
        assert_eq!(loaded.owned_cards(), game.owned_cards());
        assert_eq!(loaded.store_stock(&loaded.position).len(), 3);
        old.config.allowance += 1;
        let mut changed = save;
        changed.signature = data_signature(&old).unwrap();
        assert!(changed.restore(data).is_err());
    }

    #[test]
    fn corrupt_incompatible_or_invalid_saves_are_rejected() {
        let data = data();
        let original = Game::new(data.clone(), 1867).snapshot().unwrap();
        let mut save = original.clone();
        save.version = 999;
        assert!(save.restore(data.clone()).is_err());
        let mut save = original.clone();
        save.signature = "different".into();
        assert!(save.restore(data.clone()).is_err());
        let mut save = original.clone();
        save.state.student.housing = usize::MAX;
        assert!(save.restore(data.clone()).is_err());
        let mut save = original.clone();
        save.state.map_index = usize::MAX;
        assert!(save.restore(data.clone()).is_err());
        let mut save = original.clone();
        save.state.hand.push("missing card".into());
        assert!(save.restore(data.clone()).is_err());
        let mut changed = (*data).clone();
        changed.config.allowance += 1;
        assert!(original.restore(Arc::new(changed)).is_err());
    }
}
