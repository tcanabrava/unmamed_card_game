//! The terrain under the city graph: generated once per city by
//! `ht_terrain`, rendered once per season into a texture, drawn as a sprite.

use crate::prelude::*;
use bevy::asset::RenderAssetUsages;
use bevy::image::ImageSampler;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use ht_terrain::{Season, Terrain};
use std::collections::HashMap;

/// Same city, same terrain: the seed doesn't depend on the game seed.
const TERRAIN_SEED: u64 = 1867;
/// Darken the terrain a little so the graph on top stays readable.
const TERRAIN_TINT: Color = Color::srgb(0.82, 0.82, 0.82);

#[derive(Resource, Default)]
pub(crate) struct TerrainCache {
    /// City (or map) the terrain was generated for.
    city: Option<String>,
    terrain: Option<Terrain>,
    images: HashMap<Season, Handle<Image>>,
    /// What the sprite currently shows.
    shown: Option<(String, Season)>,
}

#[derive(Component)]
pub(crate) struct TerrainSprite;

fn to_image(terrain: &Terrain, season: Season) -> Image {
    let mut image = Image::new(
        Extent3d { width: terrain.width as u32, height: terrain.height as u32, depth_or_array_layers: 1 },
        TextureDimension::D2,
        terrain.render(season),
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    );
    // Crisp pixels: the SimCity look.
    image.sampler = ImageSampler::nearest();
    image
}

/// Makes sure the sprite shows the terrain of the current map and season.
pub(crate) fn update_terrain(
    mut commands: Commands,
    state: Res<UiState>,
    mut cache: ResMut<TerrainCache>,
    mut images: ResMut<Assets<Image>>,
    sprites: Query<Entity, With<TerrainSprite>>,
) {
    let map = state.game.map();
    let city = map.city.clone().unwrap_or_else(|| map.id.clone());
    let season = Season::from_id(&state.game.season().id);
    let key = (city.clone(), season);
    if cache.shown.as_ref() == Some(&key) {
        return;
    }
    if cache.city.as_ref() != Some(&city) {
        cache.terrain = Some(ht_terrain::generate(map, TERRAIN_SEED));
        cache.images.clear();
        cache.city = Some(city);
    }
    let Some(terrain) = cache.terrain.as_ref() else { return };
    let (size, centre) = (terrain.size(), terrain.centre());
    let handle = match cache.images.get(&season) {
        Some(h) => h.clone(),
        None => {
            let h = images.add(to_image(terrain, season));
            cache.images.insert(season, h.clone());
            h
        }
    };
    for e in &sprites {
        commands.entity(e).despawn();
    }
    commands.spawn((
        TerrainSprite,
        Sprite { image: handle, custom_size: Some(Vec2::from(size)), color: TERRAIN_TINT, ..default() },
        Transform::from_translation(world(centre).extend(-10.0)),
        Pickable::IGNORE,
    ));
    cache.shown = Some(key);
}
