//! Place inspection and movement previews. No changes to game rules.
use crate::prelude::*;
use std::collections::BTreeMap;

pub(crate) fn shortest_route(map: &ht_core::data::Map, from: &str, to: &str) -> Vec<String> {
    if map.node(from).is_none() || map.node(to).is_none() {
        return Vec::new();
    }
    if map.navigation.is_some() {
        return if from == to {
            vec![from.to_string()]
        } else if map.distance_metres(from, to).is_some() {
            vec![from.to_string(), to.to_string()]
        } else {
            Vec::new()
        };
    }
    let mut previous = BTreeMap::from([(from.to_string(), None)]);
    let mut queue = VecDeque::from([from.to_string()]);
    while let Some(node) = queue.pop_front() {
        if node == to {
            break;
        }
        for neighbour in map.neighbours(&node) {
            if !previous.contains_key(neighbour) {
                previous.insert(neighbour.clone(), Some(node.clone()));
                queue.push_back(neighbour.clone());
            }
        }
    }
    if !previous.contains_key(to) {
        return Vec::new();
    }
    let mut result = vec![to.to_string()];
    while let Some(parent) = previous[result.last().unwrap()].as_ref() {
        result.push(parent.clone());
    }
    result.reverse();
    result
}

pub(crate) fn place_badge(kind: &str) -> &'static str {
    match kind {
        "university" => "[U]",
        "residence" | "cheap_residence" | "friend" => "[H]",
        "job" => "[€]",
        "restaurant" => "[F]",
        "bar" => "[B]",
        "hub" => "[T]",
        "abandoned" => "[A]",
        "bridge" => "[V]",
        _ => "[S]",
    }
}

/// Inspection never moves the player; explain what currently permits travel.
pub(crate) fn travel_status(phase: &Phase, current: bool, connected: bool) -> UiText {
    if current {
        return match phase {
            Phase::Move { .. } => msg("ui-stay-here-to-choose-an-action"),
            Phase::Node => msg("ui-choose-an-action"),
            Phase::Encounter(_) => msg("ui-finish-the-encounter"),
            _ => msg("ui-current-place"),
        };
    }
    match phase {
        Phase::Bus => msg("ui-roll-movement-first"),
        Phase::Move { .. } if !connected => {
            msg("ui-no-route-connects-this-place-to-your-current-stop")
        }
        Phase::Move { .. } => msg("ui-travel-ends-movement"),
        Phase::Node | Phase::Store => msg("ui-finish-this-turn-first"),
        Phase::Encounter(_) => msg("ui-finish-the-encounter-first"),
        Phase::Draft { .. } => msg("ui-choose-your-reward-first"),
        Phase::FinalExam(_) => msg("ui-defence-in-progress"),
        Phase::GameOver { .. } => msg("ui-run-ended-alternate"),
    }
}


#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn inspection_guidance_distinguishes_preview_arrival_and_disconnected_routes() {
        assert!(travel_status(&Phase::Bus, false, true).contains("Roll movement"));
        assert!(travel_status(&Phase::Move { steps: 3 }, false, true).contains("ends movement"));
        assert_eq!(
            travel_status(&Phase::Move { steps: 3 }, false, false),
            msg("ui-no-route-connects-this-place-to-your-current-stop")
        );
        assert!(travel_status(&Phase::Move { steps: 3 }, true, true).contains("Stay here"));
        assert!(travel_status(&Phase::Node, true, true).contains("Choose an action"));
        assert!(travel_status(&Phase::Node, false, true).contains("Finish this turn"));
        assert!(travel_status(&Phase::Draft { choices: vec![] }, false, true).contains("reward"));
    }

    #[test]
    fn previews_use_the_same_stop_cost_as_game_travel() {
        let data =
            ht_core::GameData::load(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/data"))
                .unwrap();
        let map = &data.maps[0];
        let distances = map.distances(&map.start);
        for node in map.nodes.iter().step_by(11) {
            let route = shortest_route(map, &map.start, &node.id);
            if let Some(metres) = map.distance_metres(&map.start, &node.id) {
                assert_eq!(
                    distances[&node.id],
                    metres.div_ceil(map.navigation.as_ref().unwrap().metres_per_point)
                );
                assert_eq!(route.first(), Some(&map.start));
                assert_eq!(route.last(), Some(&node.id));
            } else {
                assert_eq!(route.len() - 1, distances[&node.id] as usize);
            }
        }
        assert!(shortest_route(map, &map.start, "missing").is_empty());
    }
}

#[cfg(test)]
mod privacy_tests {
    use super::*;
    #[test]
    fn remote_actor_reports_do_not_reveal_locations() {
        let data =
            ht_core::GameData::load(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/data"))
                .unwrap();
        let map = &data.maps[0];
        let node = &map.nodes[0];
        for line in [
            format!("The Police are at {}.", node.name),
            format!("The Politician passes a law at {}: A new law.", node.name),
            format!("  A threat appears at {}.", node.name),
        ] {
            assert_eq!(fog_log_line(&line, map, |_| true), line);
            assert!(!fog_log_line(&line, map, |_| false).contains(&node.name));
        }
        assert_eq!(
            fog_log_line("The Police found you.", map, |_| false),
            "The Police found you."
        );
    }
    #[test]
    fn building_footprints_take_priority_over_area_anchors() {
        let data =
            ht_core::GameData::load(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/data"))
                .unwrap();
        let map = &data.maps[0];
        let mut terrain = TerrainCache::default();
        let fingerprint = ht_terrain::baked::map_fingerprint(map);
        let anchors = crate::terrain_view::city_anchors(fingerprint);
        assert_eq!(anchors.len(), 12);
        for (id, p, _, _, _) in anchors {
            terrain.anchors.insert(id.to_string(), world(*p));
            let node = map.node(id).unwrap();
            assert_eq!(map_point(node, &terrain), world(node.pos));
            let mut legacy = node.clone();
            legacy.building = None;
            assert_eq!(map_point(&legacy, &terrain), world(*p));
        }
    }
}
