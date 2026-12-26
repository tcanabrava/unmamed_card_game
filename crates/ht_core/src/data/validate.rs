//! Cross-file checks: every id refers to something that exists.

use super::*;
use std::collections::BTreeSet;

impl GameData {
    pub(crate) fn validate(&self, errs: &mut Vec<String>) {
        self.validate_battle_seasons(errs);
        if let Some(stores) = &self.stores {
            stores.validate(self, errs);
        }
        if let Some(rarities) = &self.rarities {
            rarities.validate(self, errs);
        }
        if let Some(garments) = &self.garments {
            garments.validate(self, errs);
        }
        if let Some(pairs) = &self.pairs {
            pairs.validate(self, errs);
        }
        if let Some(injuries) = &self.injuries {
            injuries.validate(self, errs);
        }
        if let Some(bosses) = &self.bosses {
            bosses.validate(self, errs);
        }
        if let Some(street) = &self.street {
            street.validate(self, errs);
        }
        let c = &self.config;
        let mut err = |s: String| errs.push(s);

        // config
        if c.housing.is_empty() {
            err("config.json: 'housing' must have at least one tier".into());
        }
        if self.housing_index(&c.start_housing).is_none() {
            err(format!(
                "config.json: start_housing '{}' is not a housing tier",
                c.start_housing
            ));
        }
        if !self.enemies.contains_key(&c.police_enemy) {
            err(format!(
                "config.json: police_enemy '{}' is not an enemy",
                c.police_enemy
            ));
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
                err(format!(
                    "config.json: starting_deck has unknown card '{id}'"
                ));
            }
        }
        let node_types: BTreeSet<&str> = self.node_types.keys().map(String::as_str).collect();
        for h in &c.housing {
            self.check_effects(
                &h.per_round,
                &format!("config.json: housing '{}'", h.id),
                &mut err,
            );
            if let Some(t) = &h.home_node_type
                && !node_types.contains(t.as_str())
            {
                err(format!(
                    "config.json: housing '{}': unknown home_node_type '{t}'",
                    h.id
                ));
            }
        }
        if self.cards.len() < c.draft_choices {
            err("config.json: draft_choices is bigger than the number of cards".into());
        }

        if c.battle_composure <= 0 {
            err("config.json: battle_composure must be positive".into());
        }
        // cards
        for card in self.cards.values() {
            let ctx = format!("cards.json: card '{}'", card.id);
            if !card.battle.valid_twist() {
                err(format!("{ctx}: incompatible battle twist"));
            }
            if !(1..=20).contains(&card.battle.power) {
                err(format!("{ctx}: battle power must be 1..=20"));
            }
            for i in &card.counters {
                if !self.enemy_cards.contains_key(i) {
                    err(format!("{ctx}: counters unknown enemy card '{i}'"));
                }
            }
            match card.kind {
                CardKind::Action => {}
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
            if e.battle.twist != ht_battle::Twist::None {
                err(format!(
                    "enemy_cards.json: {}: use enemy perks instead of student twists",
                    e.id
                ));
            }
            if !(1..=20).contains(&e.battle.power) {
                err(format!(
                    "enemy_cards.json: {}: battle power must be 1..=20",
                    e.id
                ));
            }
            self.check_effects(
                &e.effects,
                &format!("enemy_cards.json: '{}'", e.id),
                &mut err,
            );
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
        let events = self
            .system_cards
            .values()
            .filter(|s| s.kind == SystemKind::Event)
            .count();
        let mods = self
            .system_cards
            .values()
            .filter(|s| s.kind == SystemKind::Modifier)
            .count();
        if events == 0 || mods == 0 {
            err("system_cards.json: needs at least one event and one modifier".into());
        }
        for s in self.system_cards.values() {
            let ctx = format!("system_cards.json: '{}'", s.id);
            self.check_effects(&s.effects, &ctx, &mut err);
            if s.kind == SystemKind::Modifier && s.amount >= 0 {
                err(format!(
                    "{ctx}: System modifiers must have a negative amount"
                ));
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
                if let Some(slot) = a.rotates_with
                    && t.actions
                        .get(slot)
                        .is_none_or(|base| base.rotates_with.is_some())
                {
                    err(format!(
                        "{ctx}: rotates_with must point to a base action, got {slot}"
                    ));
                }
                if let Some(e) = &a.encounter
                    && !self.enemies.contains_key(e)
                {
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
            validate_navigation(m, &mut err);
            let ids: BTreeSet<&str> = m.nodes.iter().map(|n| n.id.as_str()).collect();
            if ids.len() != m.nodes.len() {
                err(format!("{file}: duplicate node ids"));
            }
            for n in &m.nodes {
                if !node_types.contains(n.kind.as_str()) {
                    err(format!(
                        "{file}: node '{}' has unknown type '{}'",
                        n.id, n.kind
                    ));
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
                    err(format!(
                        "{file}: node '{}' can't be reached from the start",
                        n.id
                    ));
                }
            }
            for o in &m.objective {
                if let Objective::Housing { at_least } = o
                    && self.housing_index(at_least).is_none()
                {
                    err(format!(
                        "{file}: objective uses unknown housing tier '{at_least}'"
                    ));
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
                        && !node_exists(n)
                    {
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

fn validate_navigation(map: &Map, err: &mut impl FnMut(String)) {
    let Some(nav) = &map.navigation else { return };
    let invalid = |detail: &str| format!("map {}: invalid building navigation: {detail}", map.id);
    if nav.metres_per_point == 0
        || !nav.map_units_per_metre.is_finite()
        || nav.map_units_per_metre <= 0.
    {
        err(invalid("distance scale"));
        return;
    }
    let mut buildings = BTreeSet::new();
    for node in &map.nodes {
        let Some(building) = &node.building else {
            err(invalid("destination has no building"));
            continue;
        };
        if !["", "mapped_main", "mapped", "estimated"].contains(&building.access_kind.as_str())
            || (building.access_kind.starts_with("mapped") && building.entrance_osm_id.is_none())
            || (building.access_kind == "estimated" && building.entrance_osm_id.is_some())
        {
            err(invalid("entrance provenance"));
        }
        if !buildings.insert(&building.osm_id) {
            err(invalid("duplicate building destination"));
        }
        if building.rings.is_empty()
            || building
                .rings
                .iter()
                .any(|r| r.len() < 3 || r.iter().flatten().any(|x| !x.is_finite()))
            || node
                .pos
                .iter()
                .chain(&building.access)
                .any(|x| !x.is_finite())
            || !building.roof_z.is_finite()
            || !building.access_z.is_finite()
        {
            err(invalid("building geometry"));
        }
        let Some(row) = nav.distances_m.get(&node.id) else {
            err(invalid("missing distance row"));
            continue;
        };
        if row.len() != map.nodes.len() || row.get(&node.id) != Some(&0) {
            err(invalid("distance row size or origin"));
        }
        for other in &map.nodes {
            if row.get(&other.id).is_none()
                || row.get(&other.id)
                    != nav.distances_m.get(&other.id).and_then(|r| r.get(&node.id))
            {
                err(invalid("missing or asymmetric distance"));
            }
        }
    }
    if nav.distances_m.len() != map.nodes.len() {
        err(invalid("distance table size"));
    }
    let lengths: Vec<f64> = nav
        .roads
        .iter()
        .map(|road| {
            if road.a.iter().chain(&road.b).any(|x| !x.is_finite())
                || !road.width.is_finite()
                || road.width <= 0.
            {
                err(invalid("road geometry"));
            }
            ((road.a[0] as f64 - road.b[0] as f64).hypot(road.a[1] as f64 - road.b[1] as f64))
                / nav.map_units_per_metre as f64
        })
        .collect();
    let mut pairs = BTreeSet::new();
    for route in &nav.routes {
        if route.a >= route.b
            || !pairs.insert((&route.a, &route.b))
            || map.node(&route.a).is_none()
            || map.node(&route.b).is_none()
        {
            err(invalid("duplicate or unknown route"));
            continue;
        }
        if route.roads.iter().any(|i| *i >= lengths.len()) {
            err(invalid("route road index"));
            continue;
        }
        if let Some(start) = map.node(&route.a).and_then(|n| n.building.as_ref()) {
            let mut at = start.access;
            let near = |a: [f32; 2], b: [f32; 2]| (a[0] - b[0]).hypot(a[1] - b[1]) < 0.02;
            for &index in &route.roads {
                let road = &nav.roads[index];
                if near(at, road.a) {
                    at = road.b;
                } else if near(at, road.b) {
                    at = road.a;
                } else {
                    err(invalid("disconnected route segments"));
                    break;
                }
            }
            if !map
                .node(&route.b)
                .and_then(|n| n.building.as_ref())
                .is_some_and(|b| near(at, b.access))
            {
                err(invalid("route does not reach building access"));
            }
        }
        let length: f64 = route.roads.iter().map(|i| lengths[*i]).sum();
        if let Some(metres) = map.distance_metres(&route.a, &route.b) {
            // Source JSON is decoded to f32 coordinates; allow a small accumulation tolerance.
            if (length - metres as f64).abs() > 2. {
                err(invalid("route length disagrees with movement distance"));
            }
        }
    }
    if let Some(transit) = &nav.transit {
        if transit.boarding_effort_m == 0 || transit.ride_distance_divisor == 0 {
            err(invalid("transit cost scale"));
            return;
        }
        let ride_lengths: Vec<f64> = transit
            .rides
            .iter()
            .map(|r| {
                if !["bus", "tram"].contains(&r.mode.as_str())
                    || r.points.len() < 2
                    || r.points.iter().flatten().any(|v| !v.is_finite())
                {
                    err(invalid("transit ride geometry"));
                }
                r.points
                    .windows(2)
                    .map(|p| {
                        (p[0][0] as f64 - p[1][0] as f64).hypot(p[0][1] as f64 - p[1][1] as f64)
                            / nav.map_units_per_metre as f64
                    })
                    .sum()
            })
            .collect();
        let mut journeys = BTreeSet::new();
        for j in &transit.journeys {
            if j.a == j.b
                || !journeys.insert((&j.a, &j.b))
                || map.node(&j.a).is_none()
                || map.node(&j.b).is_none()
                || j.boardings == 0
            {
                err(invalid("transit journey endpoints"));
                continue;
            }
            let mut walk = 0.;
            let mut riding = 0.;
            let mut bad = false;
            for leg in &j.legs {
                match leg {
                    TransitLeg::Walk { roads } => {
                        for &i in roads {
                            if let Some(length) = lengths.get(i) {
                                walk += length;
                            } else {
                                bad = true;
                            }
                        }
                    }
                    TransitLeg::Ride { rides } => {
                        for &i in rides {
                            if let Some(length) = ride_lengths.get(i) {
                                riding += length;
                            } else {
                                bad = true;
                            }
                        }
                    }
                }
            }
            let cost = walk
                + riding / transit.ride_distance_divisor as f64
                + j.boardings as f64 * transit.boarding_effort_m as f64;
            if bad
                || (cost - j.effort_m as f64).abs() > 3.
                || (walk - j.walk_m as f64).abs() > 2.
                || j.effort_m >= map.distance_metres(&j.a, &j.b).unwrap_or(0)
            {
                err(invalid("transit cost or geometry indices"));
            }
        }
    }
    if pairs.len() != map.nodes.len() * (map.nodes.len().saturating_sub(1)) / 2 {
        err(invalid("missing direct building routes"));
    }
}

#[test]
fn rejects_missing_and_chained_rotation_slots() {
    let mut data =
        GameData::load(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/data")).unwrap();
    let actions = &mut data.node_types.get_mut("university").unwrap().actions;
    actions[3].rotates_with = Some(999);
    actions[4].rotates_with = Some(3);
    let mut errors = Vec::new();
    data.validate(&mut errors);
    assert_eq!(
        errors.iter().filter(|e| e.contains("rotates_with")).count(),
        2
    );
}

#[cfg(test)]
mod navigation_validation_tests {
    use super::*;
    #[test]
    fn rejects_incomplete_or_inconsistent_offline_routes() {
        let data =
            GameData::load(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/data")).unwrap();
        let mut map = data.maps[0].clone();
        map.navigation.as_mut().unwrap().routes.pop();
        let mut errors = Vec::new();
        validate_navigation(&map, &mut |e| errors.push(e));
        assert!(
            errors
                .iter()
                .any(|e| e.contains("missing direct building routes"))
        );
        map.navigation.as_mut().unwrap().roads[0].a[0] += 500.;
        let mut errors = Vec::new();
        validate_navigation(&map, &mut |e| errors.push(e));
        assert!(errors.iter().any(|e| e.contains("route length disagrees")));
    }
}
