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

#[derive(Resource, Default)]
pub(crate) struct TerrainCache {
    key: Option<(String, Season)>,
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
        unlit: true,
        ..default()
    });
    let ground_mesh = meshes.add(Rectangle::from_size(Vec2::from(city.size)));
    commands.spawn((
        CityTerrain,
        Mesh3d(ground_mesh.clone()),
        MeshMaterial3d(ground_material.clone()),
        Transform::from_translation(world(city.centre).extend(0.0)),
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
