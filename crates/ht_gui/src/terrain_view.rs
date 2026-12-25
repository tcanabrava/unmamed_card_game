//! The city baked by build.rs for the current chapter, this game's anchors and route previews.
use crate::prelude::*;
use ht_terrain::{Season, baked::map_fingerprint};

include!(concat!(env!("OUT_DIR"), "/city_assets.rs"));

pub(crate) struct MappedLocation {
    pub name: String,
    pub placement: ht_terrain::anchors::AnchorPlacement,
}

#[derive(Resource, Default)]
pub(crate) struct TerrainCache {
    key: Option<(String, Season, usize)>,
    pub(crate) revision: u64,
    pub(crate) streets: Arc<ht_terrain::street_routes::StreetRoutes>,
    pub(crate) route_segments: Vec<[[f32; 3]; 2]>,
    pub(crate) ride_segments: Vec<[[f32; 3]; 2]>,
    pub(crate) boarding_markers: Vec<[f32; 3]>,
    pub(crate) route_notice: UiText,
    pub(crate) building_sites: std::collections::BTreeMap<String, (String, bool, u32, String)>,
    route_key: Option<(String, Option<String>, u64, ht_core::data::TravelMode)>,
    pub(crate) navigation_height: f32,
    pub(crate) bounds: Option<MapBounds>,
    pub(crate) map_units_per_metre: Option<f32>,
    pub(crate) minimap: Arc<Vec<[u8; 4]>>,
    pub(crate) anchors: std::collections::BTreeMap<String, Vec2>,
    pub(crate) anchor_details: std::collections::BTreeMap<String, MappedLocation>,
}
impl TerrainCache {
    pub fn travel_groups(&self, game: &Game, from: &str, to: &str) -> Vec<Vec<[[f32; 3]; 2]>> {
        let mut groups = Vec::new();
        if game.travel_mode == ht_core::data::TravelMode::Transit
            && let Some(journey) = self
                .streets
                .transit_journeys
                .iter()
                .find(|j| j.a == from && j.b == to)
        {
            for leg in &journey.legs {
                match leg {
                    ht_core::data::TransitLeg::Walk { roads } => {
                        for &id in roads {
                            groups.push(self.streets.shared[id].segments.clone());
                        }
                    }
                    ht_core::data::TransitLeg::Ride { rides } => {
                        for &id in rides {
                            groups.push(self.streets.transit_rides[id].segments.clone());
                        }
                    }
                }
            }
            return groups;
        }
        walking_groups(game.map(), &self.streets, from, to)
    }
}

pub(crate) fn walking_groups(map: &ht_core::data::Map, streets: &ht_terrain::street_routes::StreetRoutes, from: &str, to: &str) -> Vec<Vec<[[f32; 3]; 2]>> {
    let mut groups = Vec::new();
    for pair in shortest_route(map, from, to).windows(2) {
        if let Some(link) =
            streets.links.iter().find(|l| {
                (l.a == pair[0] && l.b == pair[1]) || (l.b == pair[0] && l.a == pair[1])
            })
        {
            let mut roads: Vec<_> = link
                .indices
                .iter()
                .map(|i| streets.shared[*i].segments.clone())
                .collect();
            if !link.segments.is_empty() {
                roads.push(link.segments.clone());
            }
            if link.a != pair[0] {
                roads.reverse();
            }
            groups.extend(roads);
        }
    }
    groups
}
/// Tells `ht_map_view` which baked city, season and light to show, and
/// looks up this game's anchors for it.
pub(crate) fn update_terrain(
    state: Res<UiState>,
    mut cache: ResMut<TerrainCache>,
    mut city: ResMut<CityView>,
    mut lighting: ResMut<ht_map_view::MapLighting>,
    mut attribution: Query<&mut TranslatedText, With<crate::setup::MapAttribution>>,
) {
    let map = state.game.map();
    let key = (
        map.id.clone(),
        Season::from_id(&state.game.season().id),
        Arc::as_ptr(&state.data) as usize,
    );
    let seasonal_lighting = ht_map_view::MapLighting {
        ambient_occlusion: lighting.ambient_occlusion,
        shadows: lighting.shadows,
        ..if state.game.is_night() {
            ht_map_view::MapLighting::night(key.1)
        } else {
            ht_map_view::MapLighting::season(key.1)
        }
    };
    lighting.set_if_neq(seasonal_lighting);
    if cache.key.as_ref() == Some(&key) {
        return;
    }
    let fingerprint = map_fingerprint(map);
    if let Ok(mut label) = attribution.single_mut() {
        label.0 = match city_elevation_credit(fingerprint) {
            Some(source) => msg("map-attribution-with-elevation").arg("source", source),
            None => msg("map-attribution"),
        };
    }
    let bytes = city_bytes(fingerprint).unwrap_or_else(|| panic!(
        "No baked city for map {}. Rebuild with HT_CITY_DATA pointing to the data directory used by --data.", map.id
    ));
    city.source = Some(CitySource {
        key: format!("{}:{}", key.0, key.2),
        bytes: bytes.into(),
        season: key.1,
    });
    cache.anchors = city_anchors(fingerprint)
        .iter()
        .map(|(id, p, _, _, _)| (id.to_string(), world(*p)))
        .collect();
    cache.anchor_details = city_anchors(fingerprint)
        .iter()
        .map(|(id, _, name, _, placement)| {
            (
                id.to_string(),
                MappedLocation {
                    name: name.to_string(),
                    placement: *placement,
                },
            )
        })
        .collect();
    cache.building_sites = map
        .nodes
        .iter()
        .filter_map(|n| {
            n.building.as_ref().map(|b| {
                (
                    n.id.clone(),
                    (
                        b.osm_id.clone(),
                        b.fictional,
                        b.access_distance_m,
                        b.access_kind.clone(),
                    ),
                )
            })
        })
        .collect();
    cache.map_units_per_metre = city_scale(fingerprint);
    cache.key = Some(key);
}

/// Mirrors what `ht_map_view` loaded, so the rest of the GUI reads one cache.
pub(crate) fn sync_terrain(city: Res<CityView>, mut cache: ResMut<TerrainCache>) {
    if cache.revision == city.revision {
        return;
    }
    cache.revision = city.revision;
    cache.navigation_height = city.navigation_height;
    cache.bounds = city.bounds;
    cache.minimap = city.minimap.clone();
    cache.streets = city.streets.clone();
    cache.route_key = None;
}

/// Verified OSM anchors override only display coordinates; stop costs and game
/// connectivity are unchanged. Unverified stops retain their schematic position.
pub(crate) fn map_point(node: &ht_core::data::MapNode, terrain: &TerrainCache) -> Vec2 {
    if node.building.is_some() {
        return world(node.pos);
    }
    terrain
        .anchors
        .get(&node.id)
        .copied()
        .unwrap_or_else(|| world(node.pos))
}

/// Never expose the identity of an unexplored place through provenance text.
pub(crate) fn location_description(
    terrain: &TerrainCache,
    node: &str,
    known: bool,
) -> (UiText, Option<UiText>) {
    use ht_terrain::anchors::AnchorPlacement;
    if !known {
        return (msg("location-unexplored"), None);
    }
    if let Some((_id, fictional, gap, kind)) = terrain.building_sites.get(node) {
        let venue = msg(if *fictional {
            "location-game-venue"
        } else {
            "location-building"
        });
        let (entrance, hint) = match kind.as_str() {
            "mapped_main" => (msg("location-main-entrance"), msg("location-mapped-hint")),
            "mapped" => (msg("location-entrance"), msg("location-mapped-hint")),
            _ => (
                msg("location-estimated").arg("metres", *gap),
                msg("location-estimated-hint"),
            ),
        };
        return (
            msg("location-building-access")
                .arg("venue", venue)
                .arg("access", entrance),
            Some(hint),
        );
    }
    let Some(place) = terrain.anchor_details.get(node) else {
        return (msg("location-approximate"), Some(msg("location-unmatched")));
    };
    let (label, hint) = match place.placement {
        AnchorPlacement::Site => ("location-site", "location-site-hint"),
        AnchorPlacement::Access => ("location-access", "location-access-hint"),
        AnchorPlacement::AreaReference => ("location-area", "location-area-hint"),
    };
    (
        msg("location-anchor")
            .arg("label", msg(label))
            .arg("name", place.name.as_str()),
        Some(msg(hint)),
    )
}

#[cfg(test)]
mod location_tests {
    use super::*;
    use ht_terrain::anchors::AnchorPlacement;
    #[test]
    fn entrance_precision_is_explicit_and_stays_hidden_under_fog() {
        let mut cache = TerrainCache::default();
        for (kind, label) in [
            ("mapped_main", "mapped main entrance"),
            ("mapped", "mapped entrance"),
            ("estimated", "estimated access (18 m)"),
        ] {
            cache
                .building_sites
                .insert("place".into(), ("way/123".into(), true, 18, kind.into()));
            assert!(
                location_description(&cache, "place", true)
                    .0
                    .contains(label)
            );
            assert_eq!(
                location_description(&cache, "place", false),
                (msg("location-unexplored"), None)
            );
        }
    }
    #[test]
    fn unexplored_locations_never_disclose_the_anchor_source_or_precision() {
        let mut terrain = TerrainCache::default();
        for placement in [
            AnchorPlacement::Site,
            AnchorPlacement::Access,
            AnchorPlacement::AreaReference,
        ] {
            terrain.anchor_details.insert(
                "hidden".into(),
                MappedLocation {
                    name: "Secret source name".into(),
                    placement,
                },
            );
            assert_eq!(
                location_description(&terrain, "hidden", false),
                (msg("location-unexplored"), None)
            );
        }
        assert_eq!(
            location_description(&terrain, "fictional", false),
            (msg("location-unexplored"), None)
        );
    }
    #[test]
    fn access_area_and_site_labels_do_not_claim_an_exact_entrance() {
        let mut terrain = TerrainCache::default();
        for (placement, label) in [
            (AnchorPlacement::Site, "Mapped site"),
            (AnchorPlacement::Access, "Mapped access point"),
            (AnchorPlacement::AreaReference, "Mapped area reference"),
        ] {
            terrain.anchor_details.insert(
                "known".into(),
                MappedLocation {
                    name: "Mapped name".into(),
                    placement,
                },
            );
            let (title, hint) = location_description(&terrain, "known", true);
            assert_eq!(title, format!("{label} · Mapped name"));
            assert!(hint.is_some());
        }
        assert_eq!(
            location_description(&terrain, "fictional", true).0,
            "Approximate game location"
        );
    }
}

pub(crate) fn update_street_preview(
    state: Res<UiState>,
    exploration: Res<Exploration>,
    mut terrain: ResMut<TerrainCache>,
    mut buildings: BuildingClearance,
    motion: Option<Res<TravelMotion>>,
) {
    if motion.as_ref().is_some_and(|m| m.busy()) {
        return;
    }
    if terrain
        .route_key
        .as_ref()
        .is_some_and(|(from, to, fog, mode)| {
            from == &state.game.position
                && to == &state.inspected
                && *fog == exploration.revision
                && *mode == state.game.travel_mode
        })
    {
        return;
    }
    terrain.route_key = Some((
        state.game.position.clone(),
        state.inspected.clone(),
        exploration.revision,
        state.game.travel_mode,
    ));
    let stops = state
        .inspected
        .as_deref()
        .map(|s| shortest_route(state.game.map(), &state.game.position, s))
        .unwrap_or_default();
    let mut segments = Vec::new();
    let mut missing = 0;
    let journey = if state.game.travel_mode == ht_core::data::TravelMode::Transit {
        state
            .inspected
            .as_ref()
            .and_then(|to| {
                terrain
                    .streets
                    .transit_journeys
                    .iter()
                    .find(|j| j.a == state.game.position && j.b == *to)
            })
            .cloned()
    } else {
        None
    };
    let mut ride_segments = Vec::new();
    let mut boarding_markers = Vec::new();
    if let Some(journey) = &journey {
        for leg in &journey.legs {
            match leg {
                ht_core::data::TransitLeg::Walk { roads } => {
                    for &i in roads {
                        let g = &terrain.streets.shared[i];
                        segments.extend_from_slice(&g.segments);
                    }
                }
                ht_core::data::TransitLeg::Ride { rides } => {
                    for &i in rides {
                        let g = &terrain.streets.transit_rides[i];
                        ride_segments.extend_from_slice(&g.segments);
                        boarding_markers.extend_from_slice(&g.stops);
                    }
                }
            }
        }
    }
    for pair in stops.windows(2).filter(|_| journey.is_none()) {
        if let Some(link) = terrain
            .streets
            .links
            .iter()
            .find(|l| (l.a == pair[0] && l.b == pair[1]) || (l.b == pair[0] && l.a == pair[1]))
        {
            segments.extend_from_slice(&link.segments);
            for &index in &link.indices {
                let road = &terrain.streets.shared[index];
                segments.extend_from_slice(&road.segments);
            }
        } else {
            missing += 1;
        }
    }
    terrain.route_notice = if stops.len() < 2 {
        msg("ui-you-are-here-alternate")
    } else if journey.is_some() {
        msg("route-transit-notice")
    } else if segments.is_empty() {
        msg("route-disconnected")
    } else {
        msg("route-walk-notice").arg(
            "partial",
            if missing > 0 {
                msg("route-partial")
            } else {
                UiText::default()
            },
        )
    };
    // Fog remains above the paint; neither selection nor fading reveals unknown streets.
    let corridor = segments.iter().chain(&ride_segments).copied();
    buildings.update(corridor, |point| exploration.known(point));
    terrain.route_segments = segments;
    terrain.ride_segments = ride_segments;
    terrain.boarding_markers = boarding_markers;
}
