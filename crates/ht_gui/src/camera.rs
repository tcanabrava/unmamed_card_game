//! The perspective camera: pan, zoom, glide to the student, stay over the map.

use crate::prelude::*;

#[derive(Resource)]
pub(crate) struct CameraControl {
    pub(crate) zoom: f32,
    pub(crate) zoom_target: Option<f32>,
    pub(crate) roof_height: Option<f32>,
    pub(crate) focus: Vec2,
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
        CameraControl {
            zoom: 1.0,
            zoom_target: None,
            roof_height: None,
            focus: Vec2::ZERO,
            target: None,
            press: None,
            last_cursor: None,
            pan: Vec2::ZERO,
        }
    }
}

/// Leave room above the pieces for an encounter panel.
pub(crate) fn player_focus_offset(phase: &Phase) -> Vec2 {
    Vec2::new(
        RIGHT / 2.,
        if matches!(phase, Phase::Encounter(_)) {
            80.
        } else {
            -90.
        },
    )
}

pub(crate) fn camera_control(
    mut state: ResMut<UiState>,
    mut cam: ResMut<CameraControl>,
    keys: Res<ButtonInput<KeyCode>>,
    chooser: Res<RunChooser>,
    presentation: Option<Res<Presentation>>,
    motion: Option<Res<TravelMotion>>,
    browser: Option<Res<PileBrowser>>,
    time: Res<Time>,
    terrain: Res<TerrainCache>,
    window: Single<&Window>,
    mut camera: Single<&mut Transform, With<CityCamera>>,
) {
    let dt = time.delta_secs();
    if let Some(target) = cam.zoom_target {
        cam.zoom = (cam.zoom.ln() + (target.ln() - cam.zoom.ln()) * (1. - (-12. * dt).exp())).exp();
        if (cam.zoom - target).abs() < 0.0005 {
            cam.zoom = target;
            cam.zoom_target = None;
        }
    }
    let travelling = motion.as_ref().is_some_and(|m| m.busy());
    if travelling && let Some(position) = motion.as_ref().and_then(|m| m.position) {
        state.recenter = false;
        cam.target = Some(position.truncate() + Vec2::new(RIGHT / 2., -90.) * cam.zoom);
    }
    if state.recenter {
        state.recenter = false;
        if let Some(n) = state.game.map().node(&state.game.position) {
            // The visible map is left of the side panel and above the card
            // fan, so aim a bit right of and below the student.
            cam.target =
                Some(map_point(n, &terrain) + player_focus_offset(&state.game.phase) * cam.zoom);
        }
    }
    if let Some(id) = state.finder.focus.take()
        && let Some(node) = state.game.map().node(&id)
    {
        cam.target =
            Some(map_point(node, &terrain) + player_focus_offset(&state.game.phase) * cam.zoom);
    }
    let active = !matches!(state.game.phase, Phase::Encounter(_) | Phase::FinalExam(_))
        && !travelling
        && !chooser.open
        && !story_active(&state.game)
        && !presentation.is_some_and(|p| p.busy())
        && !browser.is_some_and(|p| p.open.is_some());
    let mut dir = Vec2::ZERO;
    if active && keys.any_pressed([KeyCode::KeyA, KeyCode::ArrowLeft]) {
        dir.x -= 1.0;
    }
    if active && keys.any_pressed([KeyCode::KeyD, KeyCode::ArrowRight]) {
        dir.x += 1.0;
    }
    if active && keys.any_pressed([KeyCode::KeyW, KeyCode::ArrowUp]) {
        dir.y += 1.0;
    }
    if active && keys.any_pressed([KeyCode::KeyS, KeyCode::ArrowDown]) {
        dir.y -= 1.0;
    }
    let mut pan = std::mem::take(&mut cam.pan);
    if !active {
        pan = Vec2::ZERO;
    }
    if dir != Vec2::ZERO {
        pan += dir.normalize() * 900.0 * cam.zoom * dt;
    }
    if pan != Vec2::ZERO {
        cam.target = None;
        cam.focus += pan;
    }
    if let Some(t) = cam.target {
        let p = cam.focus;
        let next = p.lerp(t, 1. - (-6. * dt).exp());
        cam.focus = next;
        if next.distance(t) < 1.0 {
            cam.target = None;
        }
    }
    // Keep the camera over the map.
    let (mut lo, mut hi) = (Vec2::splat(f32::MAX), Vec2::splat(f32::MIN));
    for n in &state.game.map().nodes {
        lo = lo.min(map_point(n, &terrain));
        hi = hi.max(map_point(n, &terrain));
    }
    if let Some(bounds) = terrain.bounds {
        lo = bounds.min;
        hi = bounds.max;
    }
    cam.focus = cam.focus.clamp(lo, hi);
    // A 60-degree vertical field of view gives zoom=1 one world unit per
    // screen pixel at the focus plane. Zooming in smoothly reveals facades.
    let distance = window.height() * cam.zoom / (2.0 * (std::f32::consts::PI / 6.0).tan());
    let tilt = ((1.5 - cam.zoom) / (1.5 - MIN_ZOOM)).clamp(0.0, 1.0) * 0.85;
    let navigation_height = terrain.navigation_height.max(MAP_HEIGHT);
    let mut roof_height = state
        .inspected
        .as_deref()
        .and_then(|id| state.game.map().node(id))
        .or_else(|| state.game.map().node(&state.game.position))
        .and_then(|n| n.building.as_ref())
        .map_or(navigation_height, |b| b.roof_z + 6.);
    if travelling && let Some(position) = motion.as_ref().and_then(|m| m.position) {
        roof_height = position.z;
    }
    // Keep roof-attached destinations centred while the camera remains above the fog plane.
    let roof_height = cam.roof_height.map_or(roof_height, |current| {
        current + (roof_height - current) * (1. - (-12. * dt).exp())
    });
    cam.roof_height = Some(roof_height);
    let focus = (cam.focus - Vec2::Y * (navigation_height - roof_height) * tilt.tan())
        .extend(navigation_height);
    camera.translation = focus + Vec3::new(0.0, -tilt.sin(), tilt.cos()) * distance;
    camera.look_at(focus, Vec3::Y);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn zoom_moves_toward_the_wheel_target_without_snapping() {
        let directory =
            std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/data"));
        let data = Arc::new(GameData::load(&directory).unwrap());
        let game = Game::new(data.clone(), 1867);
        let state = UiState {
            game,
            data,
            inspected: None,
            finder: default(),
            dirty: true,
            map_dirty: true,
            log: default(),
            selected: vec![],
            picked: None,
            last_size: Vec2::ZERO,
            recenter: false,
            turn_marker: (0, 0),
        };
        let chooser = RunChooser::new(&state, directory);
        let mut app = App::new();
        app.insert_resource(state)
            .insert_resource(chooser)
            .init_resource::<TerrainCache>()
            .init_resource::<ButtonInput<KeyCode>>()
            .insert_resource(Time::<()>::default())
            .insert_resource(CameraControl {
                zoom: 1.,
                zoom_target: Some(0.4),
                ..default()
            })
            .add_systems(Update, camera_control);
        app.world_mut().spawn(Window::default());
        app.world_mut().spawn((CityCamera, Transform::default()));
        for i in 0..90 {
            let previous = app.world().resource::<CameraControl>().zoom;
            app.world_mut()
                .resource_mut::<Time>()
                .advance_by(std::time::Duration::from_secs_f32(1. / 60.));
            app.update();
            let current = app.world().resource::<CameraControl>().zoom;
            assert!(current <= previous && current >= 0.4);
            if i == 0 {
                assert!(current > 0.4 && current < 1.);
            }
        }
        assert_eq!(app.world().resource::<CameraControl>().zoom, 0.4);
    }
}
