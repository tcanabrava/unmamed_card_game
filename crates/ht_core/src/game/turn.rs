//! The flow of a round: upkeep, arriving at a node, the System's turn.

use super::*;

impl Game {
    pub(crate) fn start_round(&mut self) {
        if self.pending_end.is_some() {
            return;
        }
        self.round += 1;
        let data = Arc::clone(&self.data);
        let cfg = &data.config;
        if self.round > cfg.deadline_rounds {
            self.say("You ran out of time.".to_string());
            self.set_end(EndingCause::GaveUp);
            return;
        }
        let season = self.season().clone();
        if self.round == 1 || (self.round - 1).is_multiple_of(cfg.season_length) {
            self.say(format!("════ {} ════\n{}", season.name, season.text));
            if self.round == 1 {
                let map = self.map();
                let msg = format!("══ {} ══\n{}\nGoal: {}", map.name, map.intro, self.objective_text());
                self.say(msg);
            }
        }
        self.say(format!("── Round {} ──", self.round));

        let tier = self.housing().clone();
        if self.round > 1 && !tier.no_draw {
            self.draw_card();
        }
        if self.round.is_multiple_of(cfg.rent_interval) && cfg.allowance > 0 {
            self.say(cfg.allowance_text.clone());
            self.apply_effects(&[Effect::Money { amount: cfg.allowance }], None);
        }
        if self.round.is_multiple_of(cfg.rent_interval) && self.student.rent > 0 {
            let amount = (self.student.rent as f32 * season.rent_multiplier).round() as i32;
            self.say(format!("Rent is due: €{amount}."));
            self.apply_effects(&[Effect::Money { amount: -amount }], None);
        }
        if !tier.per_round.is_empty() {
            self.say(format!("Living on the {}:", tier.name.to_lowercase()));
            self.apply_effects(&tier.per_round, None);
        }
        if let Some(p) = &season.periodic
            && self.round.is_multiple_of(p.every) {
                self.say(p.text.clone());
                self.apply_effects(&p.effects, None);
            }
        let round = self.round;
        self.laws.retain(|_, l| l.expires > round);

        let s = &mut self.student;
        if s.social == 0 {
            s.depressed = true;
        }
        if s.depressed && s.social >= cfg.depression_recover {
            s.depressed = false;
            s.depressed_rounds = 0;
            self.say("You feel a bit better. Not depressed anymore.".to_string());
        } else if s.depressed {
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
        self.say(format!("You arrive at {}.", self.node_name(&self.position)));
        if let Some(active) = self.laws.get(&self.position) {
            let law = &data.laws[&active.law];
            self.say(format!("New law here: “{}”. {}", law.name, law.text));
            self.apply_effects(&law.on_enter, None);
            if self.pending_end.is_some() {
                return;
            }
        }
        if self.police == self.position {
            self.start_encounter(&data.config.police_enemy, Context::Arrival, Source::Police);
        } else if let Some(e) = self.node_enemies.get(&self.position).cloned() {
            let src = Source::NodeEnemy(self.position.clone());
            self.start_encounter(&e, Context::Arrival, src);
        } else {
            self.phase = Phase::Node;
        }
    }

    pub(crate) fn system_turn(&mut self) {
        if self.pending_end.is_some() {
            return;
        }
        let data = Arc::clone(&self.data);
        let cfg = &data.config;
        self.say("── The System's turn ──".to_string());

        if self.system_hand.len() < cfg.system_hand_max
            && let Some(c) = self.system_modifiers.draw(&mut self.rng) {
                self.system_hand.push(c);
            }

        // Draw until a card fits the season; out-of-season cards are
        // discarded and come back after the next shuffle.
        let season = self.season().id.clone();
        let mut drawn = None;
        for _ in 0..data.system_cards.len() {
            let Some(id) = self.system_events.draw(&mut self.rng) else { break };
            if data.system_cards[&id].in_season(&season) {
                drawn = Some(id);
                break;
            }
            self.system_events.discard.push(id);
        }
        if let Some(id) = drawn {
            let card = &data.system_cards[&id];
            self.say(format!("The System plays “{}”: {}", card.name, card.text));
            self.apply_effects(&card.effects, None);
            self.system_events.discard.push(id);
            if self.pending_end.is_some() {
                return;
            }
        }

        // The Politician wanders and passes a law wherever they stop.
        for _ in 0..self.rng.die(6) {
            let next = self.rng.pick(data.maps[self.map_index].neighbours(&self.politician)).cloned();
            if let Some(n) = next {
                self.politician = n;
            }
        }
        let laws: Vec<&String> = data.laws.keys().collect();
        if let Some(law) = self.rng.pick(&laws) {
            let l = &data.laws[*law];
            let msg = format!("The Politician passes a law at {}: “{}”. {}", self.node_name(&self.politician), l.name, l.text);
            self.say(msg);
            self.laws.insert(
                self.politician.clone(),
                ActiveLaw { law: (*law).clone(), expires: self.round + cfg.law_duration },
            );
        }

        // The Police follow the shortest path toward the student.
        let steps = if self.police_cooldown > 0 {
            self.police_cooldown -= 1;
            0
        } else {
            self.rng.die(cfg.police_die)
        };
        let dist = self.map().distances(&self.position);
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
        if self.police == self.position {
            self.say("The Police found you.".to_string());
            self.start_encounter(&cfg.police_enemy, Context::SystemTurn, Source::Police);
            return;
        }
        let msg = format!("The Police are at {}.", self.node_name(&self.police));
        self.say(msg);
        self.start_round();
    }
}
