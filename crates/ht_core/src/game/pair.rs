//! Two enemies at once: the host's half of [`ht_battle::Partner`].
use super::*;
use ht_battle::{Partner, Trick};

/// Cards of the enemy the student is not aiming at.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Table {
    pub hand: Vec<String>,
    pub pile: Pile,
    pub plan: Vec<String>,
}

impl Encounter {
    fn swap_tables(&mut self) {
        if let Some(other) = &mut self.partner {
            std::mem::swap(&mut self.enemy_hand, &mut other.hand);
            std::mem::swap(&mut self.enemy_pile, &mut other.pile);
            std::mem::swap(&mut self.enemy_plan, &mut other.plan);
        }
    }

    /// Turn to the other enemy, with their cards.
    pub(crate) fn turn_around(&mut self) -> bool {
        let turned = self.fight.aim();
        if turned {
            self.swap_tables();
        }
        turned
    }

    /// The survivor takes the place of a beaten enemy, who is returned.
    pub(crate) fn step_up(&mut self) -> Option<String> {
        let fallen = self.enemy.clone();
        if !self.fight.promote() {
            return None;
        }
        self.swap_tables();
        self.partner = None;
        Some(fallen)
    }

    /// Everyone still standing, the one being aimed at first.
    pub fn enemies(&self) -> Vec<&str> {
        std::iter::once(self.enemy.as_str())
            .chain(self.fight.partner.as_ref().map(|p| p.enemy.as_str()))
            .collect()
    }

    pub fn is_pair(&self) -> bool {
        self.fight.partner.is_some()
    }

    /// What a save has to get right about two enemies, besides each alone.
    pub(crate) fn validate_pair(&self, data: &GameData) -> Result<(), String> {
        let sound = |fight: &ht_battle::Fight, table: &Table| -> Option<bool> {
            let other = fight.partner.as_ref()?;
            let pair = data.pair_of(&fight.enemy)?;
            let aimed = pair.enemies.iter().position(|id| *id == fight.enemy)?;
            let tricks = if aimed == 0 {
                [Trick::None, pair.trick]
            } else {
                [pair.trick, Trick::None]
            };
            let cards = |plan: &[String]| -> Option<Vec<_>> {
                plan.iter()
                    .map(|id| data.enemy_cards.get(id).map(|card| card.battle))
                    .collect()
            };
            Some(
                other.enemy == pair.enemies[1 - aimed]
                    && [fight.trick, other.trick] == tricks
                    && fight.anger > 0
                    && cards(&self.enemy_plan)? == fight.plan
                    && cards(&table.plan)? == other.plan,
            )
        };
        self.partner
            .as_ref()
            .and_then(|table| sound(&self.fight, table))
            .filter(|sound| *sound)
            .map(|_| ())
            .ok_or_else(|| "Invalid saved-game state.".to_string())
    }
}

impl Game {
    /// Aim the next cards at the other enemy. Free, as often as you like.
    pub fn encounter_aim(&mut self) -> ActionResult {
        let Phase::Encounter(enc) = &mut self.phase else {
            return Err(message("core-encounter-error-you-are-not-in-an-encounter"));
        };
        if !enc.turn_around() {
            return Err(message("core-encounter-error-only-one"));
        }
        Ok(())
    }

    /// Does whoever is in the way bring their friend?
    pub(crate) fn street_pair(&mut self, enemy: &str) -> Option<Pair> {
        let data = Arc::clone(&self.data);
        let pair = data.pair_of(enemy)?;
        let chance = if let Some(first) = &pair.backup_from {
            // A helper met elsewhere can't bring the leader out of their area.
            if enemy != pair.enemies[0]
                || !data.maps[..=self.map_index].iter().any(|m| m.id == *first)
            {
                return None;
            }
            data.backup_chance()
        } else {
            data.pair_chance(&self.map().id)
        };
        (chance > 0 && self.rng.chance(chance)).then(|| pair.clone())
    }

    /// The helper, with a shuffled deck of their own.
    pub(crate) fn partner(&mut self, pair: &Pair) -> (Partner, Table) {
        let data = Arc::clone(&self.data);
        let enemy = &data.enemies[&pair.enemies[1]];
        let profile = data.battle_profile(self.map_index);
        let deck = profile.enemy_deck(enemy);
        (
            Partner::new(
                &enemy.id,
                enemy.passive,
                pair.trick,
                data.pair_resolve(profile, enemy),
                deck.clone(),
            ),
            Table {
                hand: Vec::new(),
                pile: Pile::new(deck, &mut self.rng),
                plan: Vec::new(),
            },
        )
    }

    /// One of two is down. The other one takes it personally.
    pub(crate) fn drop_beaten(&mut self, enc: &mut Encounter) {
        let Some(fallen) = enc.step_up() else {
            return;
        };
        let data = Arc::clone(&self.data);
        let name = |id: &str| content("enemy", id, "name", &data.enemies[id].name);
        self.say(
            message("core-encounter-one-down")
                .arg("fallen", name(&fallen))
                .arg("other", name(&enc.enemy)),
        );
        if let Some(memory) = data.enemies[&fallen].memory.clone()
            && enc.context != Context::Practice
        {
            self.remember(memory);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ht_battle::{Card, CardKind, Side};

    fn data(difficulty: &str) -> Arc<GameData> {
        Arc::new(
            GameData::load_difficulty(
                concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/data"),
                difficulty,
            )
            .unwrap(),
        )
    }
    fn practice(id: &str, seed: u64) -> Game {
        Game::practice_battle(data("hard"), seed, id).unwrap()
    }
    fn enc(g: &mut Game) -> &mut Encounter {
        let Phase::Encounter(enc) = &mut g.phase else {
            panic!("no battle")
        };
        enc
    }

    #[test]
    fn every_pair_can_be_practised_and_the_reply_is_as_announced() {
        let data = data("hard");
        for pair in &data.pairs.as_ref().unwrap().pairs {
            for seed in 0..6 {
                let mut g = Game::practice_battle(data.clone(), seed, &pair.id()).unwrap();
                if seed % 2 == 1 {
                    g.encounter_aim().unwrap();
                }
                for round in 0..3 {
                    let e = enc(&mut g);
                    e.fight.patience = 12;
                    assert_eq!(e.enemies().len(), 2);
                    let aimed = e.enemy.clone();
                    let count = e.enemy_plan.len() + e.partner.as_ref().unwrap().plan.len();
                    assert!((2..=4).contains(&count));
                    let promised = e.incoming_damage(e.fight.plan.clone());
                    // Saved and loaded half way, nothing changes.
                    if round == 1 {
                        g = g.snapshot().unwrap().restore(data.clone()).unwrap();
                    }
                    g.encounter_pass().unwrap();
                    let events = g.drain_battle_feedback();
                    let damage: i32 = events
                        .iter()
                        .filter_map(|e| e.play.as_ref())
                        .map(|p| p.result.damage)
                        .sum();
                    assert_eq!(damage, promised, "{} {seed}", pair.id());
                    if !matches!(g.phase, Phase::Encounter(_)) {
                        break;
                    }
                    assert_eq!(events.len(), count);
                    assert_eq!(enc(&mut g).enemy, aimed, "the aim stays");
                }
            }
        }
    }

    #[test]
    fn beating_one_cancels_their_cards_and_the_survivor_fights_on_alone() {
        let mut g = practice("landlord+politician", 7);
        g.encounter_aim().unwrap();
        let strike = g
            .data
            .cards
            .values()
            .find(|c| c.battle.kind == CardKind::Attack)
            .unwrap()
            .id
            .clone();
        g.hand[0] = strike;
        let e = enc(&mut g);
        assert_eq!((e.enemy.as_str(), e.fight.trick), ("politician", Trick::Shelter));
        e.fight.resolve = 1;
        e.enemy_state.shield = 0;
        let landlord = e.partner.as_ref().unwrap().plan.clone();
        g.encounter_play(0, &[]).unwrap();
        let e = enc(&mut g);
        assert_eq!(e.enemies(), ["landlord"]);
        assert_eq!((&e.enemy_plan, e.enemy_state.power), (&landlord, 1));
        assert!(g.encounter_aim().is_err());
        let data = g.data.clone();
        let mut g = g.snapshot().unwrap().restore(data).unwrap();
        g.drain_battle_feedback();
        g.encounter_pass().unwrap();
        assert_eq!(g.drain_battle_feedback().len(), landlord.len());
        enc(&mut g).play(Side::Player, Card::new(CardKind::Attack, 20)).unwrap();
    }

    #[test]
    fn only_the_leader_can_bring_backup_from_autumn_onward() {
        for difficulty in ["easy", "normal", "hard"] {
            let mut game = Game::new(data(difficulty), 1);
            for (leader, helper) in [
                ("gare_dealer", "pickpocket"),
                ("petition_scammer", "campaigner"),
                ("fake_collector", "beggar"),
            ] {
                for chapter in 0..4 {
                    game.map_index = chapter;
                    let mut joined = 0;
                    for _ in 0..100 {
                        assert!(game.street_pair(helper).is_none());
                        if let Some(pair) = game.street_pair(leader) {
                            assert_eq!(pair.enemies, [leader, helper]);
                            joined += 1;
                        }
                    }
                    assert_eq!(joined > 0, chapter > 0);
                    assert!(joined < 100);
                }
            }
        }
    }

    #[test]
    fn pairs_pay_more_and_only_meet_the_student_where_they_should() {
        let data = data("hard");
        for id in data.enemies.keys() {
            let mut g = Game::new(data.clone(), 1);
            g.map_index = 1;
            let found = (0..200).filter(|_| g.street_pair(id).is_some()).count();
            let eligible = data.pair_of(id).is_some_and(|pair| {
                pair.backup_from.is_none() || *id == pair.enemies[0]
            });
            assert_eq!(found > 0, eligible, "{id}");
        }
        let mut g = Game::new(data.clone(), 1);
        g.student.social = 3;
        let pair = data.pair_of("police").unwrap().clone();
        g.start_pair(&pair, Context::Arrival, Source::Street);
        let Phase::Encounter(mut e) = std::mem::replace(&mut g.phase, Phase::Node) else {
            panic!()
        };
        e.fight.resolve = 0;
        let memories = g.memories.len();
        g.drop_beaten(&mut e);
        assert_eq!(e.enemy, "aggressive_drunk");
        g.end_encounter(e, EncounterResult::Won);
        assert_eq!(g.student.social, 5);
        assert_eq!(g.memories.len(), memories + 2);
        assert!(matches!(g.phase, Phase::Node));

        let mut g = Game::new(data.clone(), 1);
        g.start_pair(&pair, Context::Arrival, Source::Street);
        let Phase::Encounter(e) = std::mem::replace(&mut g.phase, Phase::Node) else {
            panic!()
        };
        let money = g.student.money;
        g.end_encounter(e, EncounterResult::Lost);
        assert_eq!(g.student.money, money - 55, "both of them take their share");
        assert_eq!(g.student.injury, g.data.wounds().per_loss, "but it is one defeat");
    }
}
