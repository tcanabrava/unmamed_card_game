//! Load city geometry baked by build.rs; runtime only uploads meshes and seasonal colors.
use crate::prelude::*;
use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::NoFrustumCulling;
use bevy::image::ImageSampler;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use ht_terrain::{
    Season,
    baked::{building_palette, load_city, map_fingerprint},
};

include!(concat!(env!("OUT_DIR"), "/city_assets.rs"));

pub(crate) struct MappedLocation {
    pub name: String,
    pub placement: ht_terrain::anchors::AnchorPlacement,
}

#[derive(Resource, Default)]
pub(crate) struct TerrainCache {
    key: Option<(String, Season, usize)>,
    streets: ht_terrain::street_routes::StreetRoutes,
    pub(crate) route_segments: Vec<[[f32; 3]; 2]>,
    pub(crate) ride_segments: Vec<[[f32; 3]; 2]>,
    pub(crate) boarding_markers: Vec<[f32; 3]>,
    pub(crate) route_notice: UiText,
    pub(crate) building_sites: std::collections::BTreeMap<String, (String, bool, u32, String)>,
    route_key: Option<(String, Option<String>, u64, ht_core::data::TravelMode)>,
    route_mesh: Option<Handle<Mesh>>,
    pub(crate) navigation_height: f32,
    pub(crate) bounds: Option<MapBounds>,
    pub(crate) map_units_per_metre: Option<f32>,
    pub(crate) minimap: Vec<[u8; 4]>,
    pub(crate) places: Vec<ht_terrain::baked::BakedPlace>,
    pub(crate) anchors: std::collections::BTreeMap<String, Vec2>,
    pub(crate) anchor_details: std::collections::BTreeMap<String, MappedLocation>,
    meshes: Vec<Handle<Mesh>>,
    materials: Vec<Handle<StandardMaterial>>,
    image: Option<Handle<Image>>,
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
        for pair in shortest_route(game.map(), from, to).windows(2) {
            if let Some(link) =
                self.streets.links.iter().find(|l| {
                    (l.a == pair[0] && l.b == pair[1]) || (l.b == pair[0] && l.a == pair[1])
                })
            {
                let mut roads: Vec<_> = link
                    .indices
                    .iter()
                    .map(|i| self.streets.shared[*i].segments.clone())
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
}
#[derive(Component)]
pub(crate) struct CityTerrain;

pub(crate) fn update_terrain(
    mut commands: Commands,
    state: Res<UiState>,
    mut cache: ResMut<TerrainCache>,
    mut images: ResMut<Assets<Image>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    roots: Query<Entity, With<CityTerrain>>,
    mut water_materials: ResMut<Assets<crate::water_view::WaterMaterial>>,
    mut water_material: Local<Option<Handle<crate::water_view::WaterMaterial>>>,
) {
    let map = state.game.map();
    let key = (
        map.id.clone(),
        Season::from_id(&state.game.season().id),
        Arc::as_ptr(&state.data) as usize,
    );
    if cache.key.as_ref() == Some(&key) {
        return;
    }
    for entity in &roots {
        commands.entity(entity).despawn();
    }
    for handle in cache.meshes.drain(..) {
        meshes.remove(handle.id());
    }
    for handle in cache.materials.drain(..) {
        materials.remove(handle.id());
    }
    if let Some(handle) = cache.image.take() {
        images.remove(handle.id());
    }
    let fingerprint = map_fingerprint(map);
    let bytes = city_bytes(fingerprint).unwrap_or_else(|| panic!(
        "No baked city for map {}. Rebuild with HT_CITY_DATA pointing to the data directory used by --data.", map.id
    ));
    let city = load_city(bytes, key.1).expect("embedded city asset is valid");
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
    cache.navigation_height = city.navigation_height;
    let centre = world(city.centre);
    let half = Vec2::from(city.size) * 0.5;
    cache.bounds = Some(MapBounds {
        min: centre - half,
        max: centre + half,
    });
    cache.minimap = (0..160 * 160)
        .map(|i| {
            let x = (i % 160) * city.width as usize / 160;
            let y = (i / 160) * city.height as usize / 160;
            let at = (y * city.width as usize + x) * 4;
            if city.water_mask[i] != 0 {
                [24, 132, 184, 255]
            } else {
                city.ground[at..at + 4].try_into().unwrap()
            }
        })
        .collect();
    cache.places = city.places;
    cache.streets = city.streets;
    cache.route_key = None;
    let mut image = Image::new(
        Extent3d {
            width: city.width,
            height: city.height,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        city.ground,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    );
    image.sampler = ImageSampler::linear();
    let image = images.add(image);
    let ground_material = materials.add(StandardMaterial {
        base_color_texture: Some(image.clone()),
        perceptual_roughness: 1.0,
        ..default()
    });
    let mut ground = Mesh::new(
        bevy::mesh::PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    );
    ground.insert_attribute(Mesh::ATTRIBUTE_POSITION, city.ground_mesh.positions);
    ground.insert_attribute(Mesh::ATTRIBUTE_NORMAL, city.ground_mesh.normals);
    ground.insert_attribute(Mesh::ATTRIBUTE_UV_0, city.ground_mesh.uvs);
    ground.insert_indices(bevy::mesh::Indices::U32(city.ground_mesh.indices));
    let ground_mesh = meshes.add(ground);
    commands.spawn((
        CityTerrain,
        Mesh3d(ground_mesh.clone()),
        MeshMaterial3d(ground_material.clone()),
        Transform::default(),
        Pickable::IGNORE,
    ));
    let building_material = materials.add(StandardMaterial {
        perceptual_roughness: 0.9,
        ..default()
    });
    let faded_material = materials.add(StandardMaterial {
        base_color: Color::WHITE,
        alpha_mode: AlphaMode::Blend,
        perceptual_roughness: 0.9,
        ..default()
    });
    let route_material = materials.add(StandardMaterial {
        base_color: Color::WHITE,
        unlit: true,
        ..default()
    });
    let route_handle = meshes.add(empty_city_mesh());
    commands.spawn((
        CityTerrain,
        NoFrustumCulling,
        Mesh3d(route_handle.clone()),
        MeshMaterial3d(route_material.clone()),
        Transform::default(),
        Pickable::IGNORE,
    ));
    cache.route_mesh = Some(route_handle.clone());
    let mut handles = vec![ground_mesh, route_handle];
    if !city.water.positions.is_empty() {
        let mut water = Mesh::new(
            bevy::mesh::PrimitiveTopology::TriangleList,
            RenderAssetUsages::RENDER_WORLD,
        );
        water.insert_attribute(Mesh::ATTRIBUTE_POSITION, city.water.positions);
        water.insert_attribute(Mesh::ATTRIBUTE_NORMAL, city.water.normals);
        let handle = meshes.add(water);
        let material = water_material
            .get_or_insert_with(|| water_materials.add(crate::water_view::material()))
            .clone();
        commands.spawn((
            CityTerrain,
            Mesh3d(handle.clone()),
            MeshMaterial3d(material),
            Transform::default(),
            Pickable::IGNORE,
        ));
        handles.push(handle);
    }
    let palette = building_palette(key.1);
    for baked in city.meshes {
        let colors: Vec<_> = baked.palette.iter().map(|i| palette[*i as usize]).collect();
        let handle = meshes.add(city_mesh(&baked.positions, &baked.normals, &colors));
        let entity = commands
            .spawn((
                CityTerrain,
                Mesh3d(handle.clone()),
                MeshMaterial3d(building_material.clone()),
                Transform::default(),
                Pickable::IGNORE,
            ))
            .id();
        if !baked.buildings.is_empty() {
            let faded = meshes.add(empty_city_mesh());
            commands.spawn((
                CityTerrain,
                NoFrustumCulling,
                Mesh3d(faded.clone()),
                MeshMaterial3d(faded_material.clone()),
                Transform::default(),
                Pickable::IGNORE,
                bevy::light::NotShadowCaster,
            ));
            commands.entity(entity).insert(NoFrustumCulling);
            commands.entity(entity).insert(RouteBuildings::new(
                baked,
                colors,
                handle.clone(),
                faded.clone(),
            ));
            handles.push(faded);
        }
        handles.push(handle);
    }
    cache.meshes = handles;
    cache.materials = vec![
        ground_material,
        building_material,
        faded_material,
        route_material,
    ];
    cache.image = Some(image);
    cache.key = Some(key);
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

fn empty_city_mesh() -> Mesh {
    city_mesh(&[], &[], &[])
}
pub(crate) fn city_mesh(positions: &[[f32; 3]], normals: &[[f32; 3]], colors: &[[f32; 4]]) -> Mesh {
    // A zero-area triangle keeps persistent empty batches valid for the renderer.
    if positions.is_empty() {
        return city_mesh(&[[0.; 3]; 3], &[[0., 0., 1.]; 3], &[[0.; 4]; 3]);
    }
    let mut mesh = Mesh::new(
        bevy::mesh::PrimitiveTopology::TriangleList,
        RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
    );
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions.to_vec());
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals.to_vec());
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors.to_vec());
    mesh
}
fn segment_distance(p: Vec2, a: Vec2, b: Vec2) -> f32 {
    let d = b - a;
    let t = ((p - a).dot(d) / d.length_squared().max(0.0001)).clamp(0., 1.);
    p.distance(a + d * t)
}
pub(crate) fn update_street_preview(
    state: Res<UiState>,
    exploration: Res<Exploration>,
    mut terrain: ResMut<TerrainCache>,
    mut buildings: Query<&mut RouteBuildings>,
    motion: Option<Res<TravelMotion>>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    if motion.as_ref().is_some_and(|m| m.busy()) {
        return;
    }
    let key = (
        state.game.position.clone(),
        state.inspected.clone(),
        exploration.revision,
        state.game.travel_mode,
    );
    if terrain.route_key.as_ref() == Some(&key) {
        return;
    }
    terrain.route_key = Some(key);
    let stops = state
        .inspected
        .as_deref()
        .map(|s| shortest_route(state.game.map(), &state.game.position, s))
        .unwrap_or_default();
    let mut triangles = Vec::new();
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
    let mut ride_triangles = Vec::new();
    let mut ride_segments = Vec::new();
    let mut boarding_markers = Vec::new();
    if let Some(journey) = &journey {
        for leg in &journey.legs {
            match leg {
                ht_core::data::TransitLeg::Walk { roads } => {
                    for &i in roads {
                        let g = &terrain.streets.shared[i];
                        triangles.extend_from_slice(&g.triangles);
                        segments.extend_from_slice(&g.segments);
                    }
                }
                ht_core::data::TransitLeg::Ride { rides } => {
                    for &i in rides {
                        let g = &terrain.streets.transit_rides[i];
                        ride_triangles.extend_from_slice(&g.triangles);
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
            triangles.extend_from_slice(&link.triangles);
            segments.extend_from_slice(&link.segments);
            for &index in &link.indices {
                let road = &terrain.streets.shared[index];
                triangles.extend_from_slice(&road.triangles);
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
    let known_segments: Vec<_> = segments
        .iter()
        .chain(ride_segments.iter())
        .filter(|s| {
            exploration.known(Vec2::new(s[0][0], s[0][1]))
                && exploration.known(Vec2::new(s[1][0], s[1][1]))
        })
        .copied()
        .collect();
    terrain.route_segments = segments;
    terrain.ride_segments = ride_segments;
    terrain.boarding_markers = boarding_markers;
    if let Some(handle) = &terrain.route_mesh {
        let walk_count = triangles.len() * 3;
        let positions: Vec<_> = triangles
            .into_iter()
            .chain(ride_triangles)
            .flatten()
            .collect();
        let normals = vec![[0., 0., 1.]; positions.len()];
        let colors: Vec<_> = (0..positions.len())
            .map(|i| {
                if i < walk_count {
                    GOLD.to_linear().to_f32_array()
                } else {
                    PLAYER_COLOR.to_linear().to_f32_array()
                }
            })
            .collect();
        if let Some(mut mesh) = meshes.get_mut(handle) {
            *mesh = city_mesh(&positions, &normals, &colors);
        }
    }
    for mut batch in &mut buildings {
        let mask: Vec<_> = batch
            .baked
            .buildings
            .iter()
            .map(|&(start, end)| {
                let vertices = &batch.baked.positions[start as usize..end as usize];
                let mut min = Vec2::splat(f32::INFINITY);
                let mut max = Vec2::splat(f32::NEG_INFINITY);
                for p in vertices {
                    let p = Vec2::new(p[0], p[1]);
                    min = min.min(p);
                    max = max.max(p);
                }
                let centre = (min + max) * 0.5;
                building_near_route(centre, centre.distance(max), &known_segments, &exploration)
            })
            .collect();
        if batch.mask == mask {
            continue;
        }
        batch.mask = mask;
    }
}

fn building_near_route(
    centre: Vec2,
    radius: f32,
    segments: &[[[f32; 3]; 2]],
    exploration: &Exploration,
) -> bool {
    exploration.known(centre)
        && segments.iter().any(|s| {
            segment_distance(
                centre,
                Vec2::new(s[0][0], s[0][1]),
                Vec2::new(s[1][0], s[1][1]),
            ) < radius + 12.
        })
}
#[cfg(test)]
mod route_tests {
    use super::*;
    #[test]
    fn fading_tracks_the_corridor_and_restores_without_a_route() {
        let mut exploration = Exploration::default();
        exploration.reveal(
            1,
            "test".into(),
            MapBounds {
                min: Vec2::splat(-2000.),
                max: Vec2::splat(2000.),
            },
            Vec2::ZERO,
        );
        let path = [[[0., 0., 1.], [100., 0., 1.]]];
        assert!(building_near_route(
            Vec2::new(40., 15.),
            5.,
            &path,
            &exploration
        ));
        assert!(!building_near_route(
            Vec2::new(40., 40.),
            5.,
            &path,
            &exploration
        ));
        assert!(!building_near_route(
            Vec2::new(40., 15.),
            5.,
            &[],
            &exploration
        ));
        let hidden = [[[1000., 0., 1.], [1100., 0., 1.]]];
        assert!(!building_near_route(
            Vec2::new(1040., 10.),
            5.,
            &hidden,
            &exploration
        ));
        assert_eq!(
            segment_distance(Vec2::new(3., 4.), Vec2::ZERO, Vec2::ZERO),
            5.
        );
    }
}
