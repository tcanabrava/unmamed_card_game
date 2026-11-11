//! Load city geometry baked by build.rs; runtime only uploads meshes and seasonal colors.
use crate::prelude::*;
use bevy::asset::RenderAssetUsages;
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
    key: Option<(String, Season)>,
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
) {
    let map = state.game.map();
    let key = (map.id.clone(), Season::from_id(&state.game.season().id));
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
            city.ground[at..at + 4].try_into().unwrap()
        })
        .collect();
    cache.places = city.places;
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
    let mut handles = vec![ground_mesh];
    let palette = building_palette(key.1);
    for baked in city.meshes {
        let colors: Vec<_> = baked
            .palette
            .iter()
            .map(|index| palette[*index as usize])
            .collect();
        let mut mesh = Mesh::new(
            bevy::mesh::PrimitiveTopology::TriangleList,
            RenderAssetUsages::RENDER_WORLD,
        );
        mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, baked.positions);
        mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, baked.normals);
        mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors);
        let handle = meshes.add(mesh);
        commands.spawn((
            CityTerrain,
            Mesh3d(handle.clone()),
            MeshMaterial3d(building_material.clone()),
            Transform::default(),
            Pickable::IGNORE,
        ));
        handles.push(handle);
    }
    cache.meshes = handles;
    cache.materials = vec![ground_material, building_material];
    cache.image = Some(image);
    cache.key = Some(key);
}

/// Verified OSM anchors override only display coordinates; stop costs and game
/// connectivity are unchanged. Unverified stops retain their schematic position.
pub(crate) fn map_point(node: &ht_core::data::MapNode, terrain: &TerrainCache) -> Vec2 {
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
) -> (String, Option<&'static str>) {
    use ht_terrain::anchors::AnchorPlacement;
    if !known {
        return ("Unexplored location".into(), None);
    }
    let Some(place) = terrain.anchor_details.get(node) else {
        return (
            "Approximate game location".into(),
            Some("This stop has not been matched to a real map feature."),
        );
    };
    let (label, hint) = match place.placement {
        AnchorPlacement::Site => (
            "Mapped site",
            "The pin identifies the site, not its exact entrance.",
        ),
        AnchorPlacement::Access => (
            "Mapped access point",
            "The pin marks access to this stop, not an exact building entrance.",
        ),
        AnchorPlacement::AreaReference => (
            "Mapped area reference",
            "The pin represents the area, not individual premises.",
        ),
    };
    (format!("{label} · {}", place.name), Some(hint))
}

#[cfg(test)]
mod location_tests {
    use super::*;
    use ht_terrain::anchors::AnchorPlacement;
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
                ("Unexplored location".into(), None)
            );
        }
        assert_eq!(
            location_description(&terrain, "fictional", false),
            ("Unexplored location".into(), None)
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
