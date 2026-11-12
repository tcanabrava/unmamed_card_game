//! Falling snow / leaves / petals, by season.

use crate::prelude::*;

/// Falling snow / leaves / petals, depending on the season. Positions are in
/// screen space and converted to world space every frame.
#[derive(Resource, Default)]
pub(crate) struct Weather {
    pub(crate) particles: Vec<(Vec2, f32, f32)>,
    pub(crate) seed: u32,
}

impl Weather {
    fn rand(&mut self) -> f32 {
        self.seed = self
            .seed
            .wrapping_mul(1_664_525)
            .wrapping_add(1_013_904_223);
        (self.seed >> 8) as f32 / (1u32 << 24) as f32
    }
}

pub(crate) fn draw_weather(
    mut gizmos: Gizmos,
    mut weather: ResMut<Weather>,
    state: Res<UiState>,
    terrain: Res<TerrainCache>,
    exploration: Res<Exploration>,
    time: Res<Time>,
    window: Single<&Window>,
    camera: Single<(&Camera, &GlobalTransform), With<CityCamera>>,
) {
    let size = Vec2::new(window.width(), window.height());
    let (camera, tf) = *camera;
    let (color, radius, speed, count) = match state.game.season().id.as_str() {
        "winter" => (Color::srgba(1.0, 1.0, 1.0, 0.8), 2.5, 40.0, 160),
        "autumn" => (Color::srgba(0.95, 0.55, 0.15, 0.7), 3.5, 35.0, 60),
        "spring" => (Color::srgba(1.0, 0.70, 0.85, 0.7), 2.5, 25.0, 70),
        _ => (Color::srgba(1.0, 0.95, 0.6, 0.25), 1.5, 8.0, 40),
    };
    while weather.particles.len() < count {
        let p = Vec2::new(weather.rand() * size.x, weather.rand() * size.y);
        let s = speed * (0.6 + weather.rand() * 0.8);
        let ph = weather.rand() * std::f32::consts::TAU;
        weather.particles.push((p, s, ph));
    }
    weather.particles.truncate(count);
    let dt = time.delta_secs();
    let t = time.elapsed_secs();

    for (p, s, ph) in weather.particles.iter_mut() {
        p.y += *s * dt;
        p.x += (t + *ph).sin() * 12.0 * dt;
        if p.y > size.y {
            p.y = TOP;
        }
        if p.x < size.x - RIGHT
            && p.y > TOP
            && let Ok(ray) = camera.viewport_to_world(tf, *p)
            && let Some(distance) = ray.intersect_plane(
                Vec3::Z * (terrain.navigation_height.max(MAP_HEIGHT) + 10.0),
                InfinitePlane3d::new(Vec3::Z),
            )
        {
            let at = ray.get_point(distance);
            if !exploration.visible(at.truncate()) {
                continue;
            }
            let scale = distance * 2.0 * (std::f32::consts::PI / 6.0).tan() / size.y;
            gizmos.circle(Isometry3d::new(at, tf.rotation()), radius * scale, color);
        }
    }
}
