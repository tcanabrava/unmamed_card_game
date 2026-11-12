use ht_core::{Game, GameData, Phase};
use std::{collections::BTreeSet, sync::Arc};
const DATA: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/data");
#[test]
fn difficulties_have_nested_connected_buildings_and_essential_services() {
    let mut previous = BTreeSet::new();
    for (difficulty, count) in [("easy", 50), ("normal", 100), ("hard", 150)] {
        let data = GameData::load_difficulty(DATA, difficulty).unwrap();
        let map = &data.maps[0];
        assert_eq!(map.nodes.len(), count);
        let ids: BTreeSet<_> = map.nodes.iter().map(|n| n.id.clone()).collect();
        assert!(previous.is_subset(&ids));
        previous = ids;
        let buildings: BTreeSet<_> = map
            .nodes
            .iter()
            .map(|n| n.building.as_ref().unwrap().osm_id.clone())
            .collect();
        assert_eq!(buildings.len(), count);
        for kind in [
            "friend",
            "residence",
            "cheap_residence",
            "restaurant",
            "job",
            "university",
            "abandoned",
        ] {
            assert!(
                map.nodes.iter().any(|n| n.kind == kind),
                "{difficulty}: missing {kind}"
            );
        }
        for chapter in &data.maps {
            assert_eq!(chapter.distances(&chapter.start).len(), count);
        }
        assert!(map.distance_metres("gare", "place_paris").unwrap() < 750);
        assert_eq!(map.distances("gare")["place_paris"], 1);
    }
}
#[test]
fn movement_uses_street_distance_and_enforces_the_budget() {
    let data = Arc::new(GameData::load(DATA).unwrap());
    let mut game = Game::new(data, 1867);
    game.phase = Phase::Move { steps: 1 };
    assert!(
        game.destinations()
            .iter()
            .any(|(id, cost)| id == "place_paris" && *cost == 1)
    );
    let far = game
        .map()
        .distances("gare")
        .into_iter()
        .find(|(_, cost)| *cost > 1)
        .unwrap()
        .0;
    assert!(game.travel(&far).is_err());
    game.travel("place_paris").unwrap();
    assert_eq!(game.position, "place_paris");
}
#[test]
fn adding_destinations_does_not_change_the_cost_of_existing_journeys() {
    let easy = GameData::load_difficulty(DATA, "easy").unwrap();
    let hard = GameData::load_difficulty(DATA, "hard").unwrap();
    for from in &easy.maps[0].nodes {
        let costs = hard.maps[0].distances(&from.id);
        for (id, cost) in easy.maps[0].distances(&from.id) {
            assert_eq!(cost, costs[&id], "{} -> {id}", from.id);
        }
    }
}

#[test]
fn transit_changes_reachability_without_spending_a_turn_and_nearby_trips_stay_walkable() {
    use ht_core::data::TravelMode;
    let data = Arc::new(GameData::load(DATA).unwrap());
    let mut game = Game::new(data, 1867);
    let nav = game.map().navigation.as_ref().unwrap();
    let transit = nav.transit.as_ref().unwrap();
    assert!(transit.rides.iter().any(|r| r.mode == "tram"));
    let journey = transit
        .journeys
        .iter()
        .find(|j| {
            j.a == "gare" && j.effort_m.div_ceil(750) < nav.distances_m["gare"][&j.b].div_ceil(750)
        })
        .unwrap()
        .clone();
    let budget = journey.effort_m.div_ceil(750);
    game.phase = Phase::Move { steps: budget };
    assert!(!game.destinations().iter().any(|(id, _)| id == &journey.b));
    let round = game.round;
    game.set_travel_mode(TravelMode::Transit).unwrap();
    assert_eq!(game.round, round);
    assert_eq!(game.position, "gare");
    assert!(game.destinations().iter().any(|(id, _)| id == &journey.b));
    assert_eq!(game.travel_distances()["place_paris"], 1);
    game.travel(&journey.b).unwrap();
    assert_eq!(game.position, journey.b);
}
