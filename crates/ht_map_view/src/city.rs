//! A baked city (`ht_terrain::baked`) as Bevy meshes: ground, water and
//! buildings in a season's colours. The host only says which city.
use crate::terrain::{TerrainMaterial, material as terrain_material, surface_image};
use crate::{MapBounds, RouteBuildings, city_mesh, empty_city_mesh, world};
use bevy::asset::RenderAssetUsages;
use bevy::camera::primitives::Aabb;
use bevy::image::ImageSampler;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use ht_terrain::{
    Season,
    baked::{BakedPlace, building_palette, load_city},
    street_routes::StreetRoutes,
};
use std::borrow::Cow;
use std::sync::Arc;

/// Which city to show. Changing `key` or `season` reloads it.
#[derive(Clone)]
pub struct CitySource {
    pub key: String,
    /// The output of `ht_terrain::baked::bake_city`.
    pub bytes: Cow<'static, [u8]>,
    pub season: Season,
}

#[derive(Resource, Default)]
pub struct CityView {
    /// Set by the host; [`update_city`] loads it.
    pub source: Option<CitySource>,
    loaded: Option<(String, Season)>,
    /// Goes up every time a city is loaded.
    pub revision: u64,
    pub streets: Arc<StreetRoutes>,
    pub navigation_height: f32,
    pub bounds: Option<MapBounds>,
    /// A 160 x 160 RGBA overview of the ground and water.
    pub minimap: Arc<Vec<[u8; 4]>>,
    pub places: Arc<Vec<BakedPlace>>,
    meshes: Vec<Handle<Mesh>>,
    materials: Vec<Handle<StandardMaterial>>,
    terrain_material: Option<Handle<TerrainMaterial>>,
    image: Option<Handle<Image>>,
    surface: Option<Handle<Image>>,
}

#[derive(Component)]
pub struct CityTerrain;

/// The material stores a city is drawn with.
#[derive(bevy::ecs::system::SystemParam)]
pub struct CityMaterials<'w, 's> {
    standard: ResMut<'w, Assets<StandardMaterial>>,
    terrain: ResMut<'w, Assets<TerrainMaterial>>,
    water: ResMut<'w, Assets<crate::water::WaterMaterial>>,
    water_handle: Local<'s, Option<Handle<crate::water::WaterMaterial>>>,
}

pub fn update_city(
    mut commands: Commands,
    mut view: ResMut<CityView>,
    mut images: ResMut<Assets<Image>>,
    mut meshes: ResMut<Assets<Mesh>>,
    roots: Query<Entity, (With<CityTerrain>, Without<ChildOf>)>,
    mut materials: CityMaterials,
) {
    let Some(source) = view.source.clone() else {
        return;
    };
    let key = (source.key.clone(), source.season);
    if view.loaded.as_ref() == Some(&key) {
        return;
    }
    let season = source.season;
    for entity in &roots {
        commands.entity(entity).despawn();
    }
    for handle in view.meshes.drain(..) {
        meshes.remove(handle.id());
    }
    for handle in view.materials.drain(..) {
        materials.standard.remove(handle.id());
    }
    if let Some(handle) = view.terrain_material.take() {
        materials.terrain.remove(handle.id());
    }
    for handle in [view.image.take(), view.surface.take()]
        .into_iter()
        .flatten()
    {
        images.remove(handle.id());
    }
    let city = load_city(&source.bytes, season).expect("baked city asset is valid");
    view.navigation_height = city.navigation_height;
    let centre = world(city.centre);
    let half = Vec2::from(city.size) * 0.5;
    view.bounds = Some(MapBounds {
        min: centre - half,
        max: centre + half,
    });
    view.minimap = Arc::new(
        (0..160 * 160)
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
            .collect(),
    );
    view.places = Arc::new(city.places);
    view.streets = Arc::new(city.streets);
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
    let surface = images.add(surface_image(city.width, city.height, city.surface));
    let ground_material =
        materials
            .terrain
            .add(terrain_material(image.clone(), surface.clone(), season));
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
        // Hills barely shade each other under this sun, and the dense
        // ground mesh would be redrawn into every shadow cascade.
        bevy::light::NotShadowCaster,
    ));
    let building_material = materials.standard.add(StandardMaterial {
        perceptual_roughness: 0.9,
        ..default()
    });
    let faded_material = materials.standard.add(StandardMaterial {
        base_color: Color::WHITE,
        alpha_mode: AlphaMode::Blend,
        perceptual_roughness: 0.9,
        ..default()
    });
    let mut handles = vec![ground_mesh];
    if !city.water.positions.is_empty() {
        let mut water = Mesh::new(
            bevy::mesh::PrimitiveTopology::TriangleList,
            RenderAssetUsages::RENDER_WORLD,
        );
        water.insert_attribute(Mesh::ATTRIBUTE_POSITION, city.water.positions);
        water.insert_attribute(Mesh::ATTRIBUTE_NORMAL, city.water.normals);
        let handle = meshes.add(water);
        let CityMaterials {
            water,
            water_handle,
            ..
        } = &mut materials;
        let material = water_handle
            .get_or_insert_with(|| water.add(crate::water::material()))
            .clone();
        commands.spawn((
            CityTerrain,
            Mesh3d(handle.clone()),
            MeshMaterial3d(material),
            Transform::default(),
            Pickable::IGNORE,
            bevy::light::NotShadowCaster,
        ));
        handles.push(handle);
    }
    let palette = building_palette(season);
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
        if baked.buildings.is_empty() {
            // Roads lie on the ground; their shadows would be invisible.
            commands.entity(entity).insert(bevy::light::NotShadowCaster);
        } else if let Some(bounds) =
            Aabb::enclosing(baked.positions.iter().copied().map(Vec3::from_array))
        {
            let faded = meshes.add(empty_city_mesh());
            commands.spawn((
                CityTerrain,
                ChildOf(entity),
                bounds,
                Visibility::Hidden,
                crate::building_fade::FadedBuildings,
                Mesh3d(faded.clone()),
                MeshMaterial3d(faded_material.clone()),
                Transform::default(),
                Pickable::IGNORE,
                bevy::light::NotShadowCaster,
            ));
            // The opaque batch keeps frustum culling: fading only moves
            // buildings out of it, so its first bounds stay valid. Culling
            // matters most for the shadow cascades, which otherwise draw
            // the whole city three times a frame.
            commands.entity(entity).insert((
                bounds,
                RouteBuildings::new(baked, colors, handle.clone(), faded.clone()),
            ));
            handles.push(faded);
        }
        handles.push(handle);
    }
    view.meshes = handles;
    view.terrain_material = Some(ground_material);
    view.surface = Some(surface);
    view.materials = vec![building_material, faded_material];
    view.image = Some(image);
    view.loaded = Some(key);
    view.revision += 1;
}
