//! Per-run, per-city exploration and its fog. The host reveals around the
//! player with `Exploration::reveal`; camera movement never reveals terrain.
use crate::{CameraControl, MapBounds};
use bevy::prelude::*;
use bevy::asset::RenderAssetUsages;
use bevy::image::ImageSampler;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use std::collections::{BTreeMap, BTreeSet};

pub const SIGHT: f32 = 380.0;
pub const FOG_SIZE: usize = 160;
struct Memory {
    bounds: MapBounds,
    visited: Vec<bool>,
}
#[derive(Resource, Default)]
pub struct Exploration {
    seed: Option<u64>,
    key: String,
    memories: BTreeMap<String, Memory>,
    pub player: Option<Vec2>,
    pub revision: u64,
}
impl Exploration {
    /// Diagnostic fixtures only; ordinary play has no reveal-all action.
    pub fn chart_for_playtest(&mut self) {
        for memory in self.memories.values_mut() {
            memory.visited.fill(true);
        }
        self.revision += 1;
    }
    pub fn reset_run(&mut self) {
        *self = Self {
            revision: self.revision + 1,
            ..default()
        };
    }
    pub fn bounds(&self) -> Option<MapBounds> {
        self.memories.get(&self.key).map(|m| m.bounds)
    }
    pub fn visible(&self, p: Vec2) -> bool {
        self.player
            .is_some_and(|player| player.distance(p) <= SIGHT)
    }
    pub fn known(&self, p: Vec2) -> bool {
        let Some(memory) = self.memories.get(&self.key) else {
            return false;
        };
        if !memory.bounds.contains(p) {
            return false;
        }
        let uv = memory.bounds.uv(p).clamp(Vec2::ZERO, Vec2::splat(0.99999));
        memory.visited
            [(uv.y * FOG_SIZE as f32) as usize * FOG_SIZE + (uv.x * FOG_SIZE as f32) as usize]
            || self.visible(p)
    }
    pub fn fraction(&self) -> f32 {
        self.memories.get(&self.key).map_or(0., |m| {
            m.visited.iter().filter(|b| **b).count() as f32 / m.visited.len() as f32
        })
    }
    pub fn reveal(&mut self, seed: u64, key: String, bounds: MapBounds, player: Vec2) -> bool {
        if self.seed != Some(seed) {
            self.memories.clear();
            self.seed = Some(seed);
            self.player = None;
        }
        let changed =
            self.key != key || self.player != Some(player) || self.bounds() != Some(bounds);
        if !changed {
            return false;
        }
        self.key = key.clone();
        self.player = Some(player);
        let memory = self.memories.entry(key).or_insert_with(|| Memory {
            bounds,
            visited: vec![false; FOG_SIZE * FOG_SIZE],
        });
        if memory.bounds != bounds {
            memory.bounds = bounds;
            memory.visited.fill(false);
        }
        for y in 0..FOG_SIZE {
            for x in 0..FOG_SIZE {
                let p = bounds.point(Vec2::new(
                    (x as f32 + 0.5) / FOG_SIZE as f32,
                    (y as f32 + 0.5) / FOG_SIZE as f32,
                ));
                if p.distance(player) <= SIGHT {
                    memory.visited[y * FOG_SIZE + x] = true;
                }
            }
        }
        self.revision += 1;
        true
    }
    pub fn pixels(&self) -> Vec<u8> {
        let Some(memory) = self.memories.get(&self.key) else {
            return vec![0; FOG_SIZE * FOG_SIZE * 4];
        };
        let player = self.player.unwrap();
        let mut pixels = Vec::with_capacity(FOG_SIZE * FOG_SIZE * 4);
        // Image row zero is north (world +y), matching the XY plane's UVs.
        for y in 0..FOG_SIZE {
            for x in 0..FOG_SIZE {
                let p = memory.bounds.point(Vec2::new(
                    (x as f32 + 0.5) / FOG_SIZE as f32,
                    1. - (y as f32 + 0.5) / FOG_SIZE as f32,
                ));
                let t = ((p.distance(player) - SIGHT * 0.65) / (SIGHT * 0.55)).clamp(0., 1.);
                // Blur persistent memory slightly, and keep the current sight
                // edge continuous instead of exposing the exploration grid.
                let mut remembered = 0.0;
                for dy in -1i32..=1 {
                    for dx in -1i32..=1 {
                        let nx = x as i32 + dx;
                        let ny = (FOG_SIZE - 1 - y) as i32 + dy;
                        if nx >= 0
                            && ny >= 0
                            && nx < FOG_SIZE as i32
                            && ny < FOG_SIZE as i32
                            && memory.visited[ny as usize * FOG_SIZE + nx as usize]
                        {
                            remembered +=
                                if dx == 0 { 2. } else { 1. } * if dy == 0 { 2. } else { 1. };
                        }
                    }
                }
                let alpha = (t * t * (3. - 2. * t)).min(1. - remembered / 16. * 0.38);
                pixels.extend([9, 14, 24, (alpha * 255.) as u8]);
            }
        }
        pixels
    }
}

#[derive(Component)]
pub struct FogPlane;
#[derive(Resource, Default)]
pub struct FogView {
    revision: u64,
    image: Option<Handle<Image>>,
    height: f32,
    bounds: Option<MapBounds>,
}

pub fn update_fog(
    mut commands: Commands,
    exploration: Res<Exploration>,
    cam: Res<CameraControl>,
    mut view: ResMut<FogView>,
    mut images: ResMut<Assets<Image>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    roots: Query<Entity, With<FogPlane>>,
) {
    let height = cam.ground_height - 4.;
    if view.revision == exploration.revision && view.height == height {
        return;
    }
    let Some(bounds) = exploration.bounds() else {
        return;
    };
    let pixels = exploration.pixels();
    if let Some(handle) = &view.image
        && let Some(mut image) = images.get_mut(handle)
    {
        image.data = Some(pixels);
    } else {
        let mut image = Image::new(
            Extent3d {
                width: FOG_SIZE as u32,
                height: FOG_SIZE as u32,
                depth_or_array_layers: 1,
            },
            TextureDimension::D2,
            pixels,
            TextureFormat::Rgba8UnormSrgb,
            RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
        );
        image.sampler = ImageSampler::linear();
        view.image = Some(images.add(image));
    }
    if view.bounds != Some(bounds) || view.height != height || roots.is_empty() {
        // Recreate only the fog quad when the city or navigation altitude changes.
        for root in &roots {
            commands.entity(root).despawn();
        }
        let material = materials.add(StandardMaterial {
            base_color_texture: view.image.clone(),
            unlit: true,
            alpha_mode: AlphaMode::Blend,
            ..default()
        });
        commands.spawn((
            FogPlane,
            Mesh3d(meshes.add(Rectangle::from_size(bounds.size()))),
            MeshMaterial3d(material),
            Transform::from_translation(((bounds.min + bounds.max) * 0.5).extend(height)),
            Pickable::IGNORE,
            bevy::light::NotShadowCaster,
            bevy::light::NotShadowReceiver,
        ));
    }
    view.bounds = Some(bounds);
    view.height = height;
    view.revision = exploration.revision;
}

#[cfg(test)]
mod tests {
    use super::*;
    fn bounds() -> MapBounds {
        MapBounds {
            min: Vec2::ZERO,
            max: Vec2::splat(2000.),
        }
    }
    #[test]
    fn moving_reveals_but_memory_does_not_reveal_current_threats() {
        let mut e = Exploration::default();
        let old = Vec2::splat(400.);
        let next = Vec2::splat(1400.);
        assert!(e.reveal(1, "city".into(), bounds(), old));
        assert!(e.known(old) && e.visible(old));
        assert!(!e.known(next));
        let count = e.fraction();
        assert!(!e.reveal(1, "city".into(), bounds(), old));
        assert_eq!(e.fraction(), count);
        assert!(e.reveal(1, "city".into(), bounds(), next));
        assert!(e.known(old) && !e.visible(old));
        assert!(e.known(next) && e.visible(next));
        assert!(e.fraction() > count);
    }
    #[test]
    fn chapters_share_city_memory_but_new_games_and_other_cities_do_not() {
        let mut e = Exploration::default();
        let a = Vec2::splat(400.);
        let b = Vec2::splat(1400.);
        e.reveal(1, "luxembourg".into(), bounds(), a);
        e.reveal(1, "other".into(), bounds(), b);
        assert!(!e.known(a));
        e.reveal(1, "luxembourg".into(), bounds(), b);
        assert!(e.known(a));
        e.reveal(2, "luxembourg".into(), bounds(), b);
        assert!(!e.known(a));
    }
    #[test]
    fn fog_is_transparent_at_player_opaque_in_unknown_and_dim_in_memory() {
        let mut e = Exploration::default();
        let a = Vec2::splat(400.);
        let b = Vec2::splat(1400.);
        let alpha = |e: &Exploration, p: Vec2| {
            let uv = bounds().uv(p);
            let x = (uv.x * FOG_SIZE as f32) as usize;
            let y = ((1. - uv.y) * FOG_SIZE as f32) as usize;
            e.pixels()[(y * FOG_SIZE + x) * 4 + 3]
        };
        e.reveal(1, "city".into(), bounds(), a);
        assert_eq!(alpha(&e, a), 0);
        assert_eq!(alpha(&e, b), 255);
        e.reveal(1, "city".into(), bounds(), b);
        assert!((140..180).contains(&alpha(&e, a)));
        assert_eq!(alpha(&e, b), 0);
    }
}

#[derive(serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExplorationSave {
    seed: Option<u64>,
    key: String,
    player: Option<[f32; 2]>,
    memories: BTreeMap<String, MemorySave>,
}
#[derive(serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct MemorySave {
    min: [f32; 2],
    max: [f32; 2],
    visited: Vec<bool>,
}
impl Exploration {
    pub fn export_save(&self) -> ExplorationSave {
        ExplorationSave {
            seed: self.seed,
            key: self.key.clone(),
            player: self.player.map(|p| p.to_array()),
            memories: self
                .memories
                .iter()
                .map(|(key, m)| {
                    (
                        key.clone(),
                        MemorySave {
                            min: m.bounds.min.to_array(),
                            max: m.bounds.max.to_array(),
                            visited: m.visited.clone(),
                        },
                    )
                })
                .collect(),
        }
    }
}
impl ExplorationSave {
    /// Validates a save for the run with this `seed`; `keys` are the cities
    /// that run can visit.
    pub fn restore(
        self,
        seed: u64,
        keys: &BTreeSet<&str>,
        revision: u64,
    ) -> Result<Exploration, String> {
        if self.seed != Some(seed)
            || !keys.contains(self.key.as_str())
            || !self.memories.contains_key(&self.key)
            || self.player.is_none_or(|p| p.iter().any(|x| !x.is_finite()))
        {
            return Err("Invalid saved exploration.".into());
        }
        let mut memories = BTreeMap::new();
        for (key, memory) in self.memories {
            let min = Vec2::from(memory.min);
            let max = Vec2::from(memory.max);
            if !keys.contains(key.as_str())
                || memory.visited.len() != FOG_SIZE * FOG_SIZE
                || !min.is_finite()
                || !max.is_finite()
                || !min.cmplt(max).all()
                || (max - min).max_element() > 1e7
            {
                return Err("Invalid saved fog grid.".into());
            }
            memories.insert(
                key,
                Memory {
                    bounds: MapBounds { min, max },
                    visited: memory.visited,
                },
            );
        }
        Ok(Exploration {
            seed: self.seed,
            key: self.key,
            player: self.player.map(Vec2::from),
            memories,
            revision,
        })
    }
}
