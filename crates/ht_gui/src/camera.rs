//! The 2D camera: pan, zoom, glide to the student, stay over the map.

use crate::prelude::*;

#[derive(Resource)]
pub(crate) struct CameraControl {
    pub(crate) zoom: f32,
    /// Where the camera is gliding to, if anywhere.
    pub(crate) target: Option<Vec2>,
    /// Mouse position when a button went down on the map, and whether the
    /// mouse has moved enough since to count as a drag.
    pub(crate) press: Option<(Vec2, bool)>,
    pub(crate) last_cursor: Option<Vec2>,
    /// Pan requested this frame (world units).
    pub(crate) pan: Vec2,
}

impl Default for CameraControl {
    fn default() -> Self {
        CameraControl { zoom: 1.0, target: None, press: None, last_cursor: None, pan: Vec2::ZERO }
    }
}

pub(crate) fn camera_control(
    mut state: ResMut<UiState>,
    mut cam: ResMut<CameraControl>,
    keys: Res<ButtonInput<KeyCode>>,
    time: Res<Time>,
    mut camera: Single<&mut Transform, With<Camera2d>>,
) {
    let dt = time.delta_secs();
    if state.recenter {
        state.recenter = false;
        if let Some(n) = state.game.map().node(&state.game.position) {
            // The visible map is left of the side panel and above the card
            // fan, so aim a bit right of and below the student.
            cam.target = Some(world(n.pos) + Vec2::new(RIGHT / 2.0, -90.0) * cam.zoom);
        }
    }
    let mut dir = Vec2::ZERO;
    if keys.any_pressed([KeyCode::KeyA, KeyCode::ArrowLeft]) {
        dir.x -= 1.0;
    }
    if keys.any_pressed([KeyCode::KeyD, KeyCode::ArrowRight]) {
        dir.x += 1.0;
    }
    if keys.any_pressed([KeyCode::KeyW, KeyCode::ArrowUp]) {
        dir.y += 1.0;
    }
    if keys.any_pressed([KeyCode::KeyS, KeyCode::ArrowDown]) {
        dir.y -= 1.0;
    }
    let mut pan = std::mem::take(&mut cam.pan);
    if dir != Vec2::ZERO {
        pan += dir.normalize() * 900.0 * cam.zoom * dt;
    }
    if pan != Vec2::ZERO {
        cam.target = None;
        camera.translation += pan.extend(0.0);
    }
    if let Some(t) = cam.target {
        let p = camera.translation.truncate();
        let next = p.lerp(t, (dt * 6.0).min(1.0));
        camera.translation = next.extend(camera.translation.z);
        if next.distance(t) < 1.0 {
            cam.target = None;
        }
    }
    // Keep the camera over the map.
    let (mut lo, mut hi) = (Vec2::splat(f32::MAX), Vec2::splat(f32::MIN));
    for n in &state.game.map().nodes {
        lo = lo.min(world(n.pos));
        hi = hi.max(world(n.pos));
    }
    let p = camera.translation.truncate().clamp(lo, hi);
    camera.translation = p.extend(camera.translation.z);
    camera.scale = Vec3::new(cam.zoom, cam.zoom, 1.0);
}
