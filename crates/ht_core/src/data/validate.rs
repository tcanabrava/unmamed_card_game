//! Cross-file checks: every id refers to something that exists.

use super::*;
use std::collections::BTreeSet;

impl GameData {
    pub(crate) fn validate(&self, errs: &mut Vec<String>) {
        let c = &self.config;
        let mut err = |s: String| errs.push(s);

        // config
        if c.housing.is_empty() {
            err("config.json: 'housing' must have at least one tier".into());
        }
        if self.housing_index(&c.start_housing).is_none() {
            err(format!("config.json: start_housing '{}' is not a housing tier", c.start_housing));
        }
        if !self.enemies.contains_key(&c.police_enemy) {
            err(format!("config.json: police_enemy '{}' is not an enemy", c.police_enemy));
        }
        if c.maps.is_empty() {
            err("config.json: 'maps' is empty".into());
        }
        if c.season_length == 0 || c.rent_interval == 0 || c.police_die == 0 {
            err("config.json: season_length, rent_interval and police_die must be > 0".into());
        }
        if c.hand_start > c.hand_max {
            err("config.json: hand_start is bigger than hand_max".into());
        }
        for id in &c.starting_deck {
            if !self.cards.contains_key(id) {
                err(format!("config.json: starting_deck has unknown card '{id}'"));
            }
        }
        let node_types: BTreeSet<&str> = self.node_types.keys().map(String::as_str).collect();
        for h in &c.housing {
            self.check_effects(&h.per_round, &format!("config.json: housing '{}'", h.id), &mut err);
            if let Some(t) = &h.home_node_type
                && !node_types.contains(t.as_str()) {
                    err(format!("config.json: housing '{}': unknown home_node_type '{t}'", h.id));
                }
        }
        if self.cards.len() < c.draft_choices {
            err("config.json: draft_choices is bigger than the number of cards".into());
        }

        // cards
        for card in self.cards.values() {
            let ctx = format!("cards.json: card '{}'", card.id);
            for i in &card.counters {
                if !self.enemy_cards.contains_key(i) {
                    err(format!("{ctx}: counters unknown enemy card '{i}'"));
                }
            }
            match card.kind {
                CardKind::Action => {
                    if card.good.is_none() || card.bad.is_none() {
                        err(format!("{ctx}: action cards need both 'good' and 'bad'"));
                    }
                    if !(1..=20).contains(&card.difficulty) {
                        err(format!("{ctx}: difficulty must be 1..=20"));
                    }
                }
                CardKind::Help => {
                    if card.good.is_none() {
                        err(format!("{ctx}: help cards need 'good'"));
                    }
                }
                CardKind::Modifier => {
                    if card.roll_bonus == 0 && card.bus_bonus == 0 {
                        err(format!("{ctx}: modifiers need roll_bonus or bus_bonus"));
                    }
                }
            }
            for o in card.good.iter().chain(card.bad.iter()) {
                self.check_effects(&o.effects, &ctx, &mut err);
            }
        }

        // enemies
        for e in self.enemy_cards.values() {
            self.check_effects(&e.effects, &format!("enemy_cards.json: '{}'", e.id), &mut err);
        }
        for e in self.enemies.values() {
            let ctx = format!("enemies.json: enemy '{}'", e.id);
            if e.deck.is_empty() {
                err(format!("{ctx}: deck is empty"));
            }
            if e.resolve <= 0 || e.patience <= 0 {
                err(format!("{ctx}: resolve and patience must be > 0"));
            }
            for i in &e.deck {
                if !self.enemy_cards.contains_key(i) {
                    err(format!("{ctx}: deck has unknown enemy card '{i}'"));
                }
            }
            for r in &e.rewards {
                if !self.cards.contains_key(r) {
                    err(format!("{ctx}: rewards has unknown card '{r}'"));
                }
            }
            self.check_effects(&e.win, &ctx, &mut err);
            self.check_effects(&e.lose, &ctx, &mut err);
        }

        // system
        let events = self.system_cards.values().filter(|s| s.kind == SystemKind::Event).count();
        let mods = self.system_cards.values().filter(|s| s.kind == SystemKind::Modifier).count();
        if events == 0 || mods == 0 {
            err("system_cards.json: needs at least one event and one modifier".into());
        }
        for s in self.system_cards.values() {
            let ctx = format!("system_cards.json: '{}'", s.id);
            self.check_effects(&s.effects, &ctx, &mut err);
            if s.kind == SystemKind::Modifier && s.amount >= 0 {
                err(format!("{ctx}: System modifiers must have a negative amount"));
            }
            for season in &s.seasons {
                if !self.seasons.iter().any(|x| &x.id == season) {
                    err(format!("{ctx}: unknown season '{season}'"));
                }
            }
        }
        if self.laws.is_empty() {
            err("laws.json: needs at least one law".into());
        }
        for l in self.laws.values() {
            self.check_effects(&l.on_enter, &format!("laws.json: '{}'", l.id), &mut err);
        }

        // seasons, node types, endings
        if self.seasons.is_empty() {
            err("seasons.json: needs at least one season".into());
        }
        for s in &self.seasons {
            if let Some(p) = &s.periodic {
                let ctx = format!("seasons.json: '{}'", s.id);
                if p.every == 0 {
                    err(format!("{ctx}: periodic.every must be > 0"));
                }
                self.check_effects(&p.effects, &ctx, &mut err);
            }
        }
        for t in self.node_types.values() {
            for a in &t.actions {
                let ctx = format!("node_types.json: '{}' action '{}'", t.id, a.label);
                if let Some(e) = &a.encounter
                    && !self.enemies.contains_key(e) {
                        err(format!("{ctx}: unknown enemy '{e}'"));
                    }
                self.check_effects(&a.effects, &ctx, &mut err);
                self.check_effects(&a.on_win, &ctx, &mut err);
            }
        }
        for cause in EndingCause::ALL {
            if !self.endings.iter().any(|e| e.cause == cause) {
                err(format!("endings.json: no ending for cause {cause:?}"));
            }
        }

        // maps
        for m in &self.maps {
            let file = format!("maps/{}.json", m.id);
            let ids: BTreeSet<&str> = m.nodes.iter().map(|n| n.id.as_str()).collect();
            if ids.len() != m.nodes.len() {
                err(format!("{file}: duplicate node ids"));
            }
            for n in &m.nodes {
                if !node_types.contains(n.kind.as_str()) {
                    err(format!("{file}: node '{}' has unknown type '{}'", n.id, n.kind));
                }
                if let Some(e) = &n.enemy
                    && !self.enemies.contains_key(e) {
                        err(format!("{file}: node '{}' has unknown enemy '{e}'", n.id));
                    }
            }
            for (node, enemy) in &m.enemies {
                if !ids.contains(node.as_str()) {
                    err(format!("{file}: 'enemies' uses unknown node '{node}'"));
                }
                if !self.enemies.contains_key(enemy) {
                    err(format!("{file}: 'enemies' uses unknown enemy '{enemy}'"));
                }
            }
            for e in &m.edges {
                for x in [&e.a, &e.b] {
                    if !ids.contains(x.as_str()) {
                        err(format!("{file}: edge uses unknown node '{x}'"));
                    }
                }
            }
            for (what, id) in [
                ("start", &m.start),
                ("exit", &m.exit),
                ("police_start", &m.police_start),
                ("politician_start", &m.politician_start),
            ] {
                if !ids.contains(id.as_str()) {
                    err(format!("{file}: {what} '{id}' is not a node"));
                }
            }
            let reach = m.distances(&m.start);
            for n in &m.nodes {
                if !reach.contains_key(&n.id) {
                    err(format!("{file}: node '{}' can't be reached from the start", n.id));
                }
            }
            for o in &m.objective {
                if let Objective::Housing { at_least } = o
                    && self.housing_index(at_least).is_none() {
                        err(format!("{file}: objective uses unknown housing tier '{at_least}'"));
                    }
            }
        }
    }

    fn check_effects(&self, effects: &[Effect], ctx: &str, err: &mut impl FnMut(String)) {
        let node_exists = |id: &str| self.maps.iter().any(|m| m.node(id).is_some());
        for e in effects {
            match e {
                Effect::SetHousing { tier, .. } if self.housing_index(tier).is_none() => {
                    err(format!("{ctx}: unknown housing tier '{tier}'"))
                }
                Effect::SpawnEnemy { enemy, node } => {
                    if !self.enemies.contains_key(enemy) {
                        err(format!("{ctx}: unknown enemy '{enemy}'"));
                    }
                    if let Some(n) = node
                        && !node_exists(n) {
                            err(format!("{ctx}: unknown node '{n}'"));
                        }
                }
                Effect::MoveTo { node } if !node_exists(node) => {
                    err(format!("{ctx}: unknown node '{node}'"))
                }
                _ => {}
            }
        }
    }
}
