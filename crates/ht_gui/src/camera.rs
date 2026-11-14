//! What the city camera should look at: the student, a found place, a journey.

use crate::prelude::*;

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

/// Describes this frame's camera to `ht_map_view`, which then moves it.
pub(crate) fn camera_control(
    mut state: ResMut<UiState>,
    mut cam: ResMut<CameraControl>,
    chooser: Res<RunChooser>,
    presentation: Option<Res<Presentation>>,
    motion: Option<Res<TravelMotion>>,
    browser: Option<Res<PileBrowser>>,
    terrain: Res<TerrainCache>,
) {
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
    cam.active = !matches!(state.game.phase, Phase::Encounter(_) | Phase::FinalExam(_))
        && !travelling
        && !chooser.open
        && !story_active(&state.game)
        && !presentation.is_some_and(|p| p.busy())
        && !browser.is_some_and(|p| p.open.is_some());
    // Keep the camera over the map.
    let (mut lo, mut hi) = (Vec2::splat(f32::MAX), Vec2::splat(f32::MIN));
    for n in &state.game.map().nodes {
        lo = lo.min(map_point(n, &terrain));
        hi = hi.max(map_point(n, &terrain));
    }
    cam.bounds = Some(terrain.bounds.unwrap_or(MapBounds { min: lo, max: hi }));
    let navigation_height = terrain.navigation_height.max(MAP_HEIGHT);
    cam.ground_height = navigation_height;
    cam.focus_height = state
        .inspected
        .as_deref()
        .and_then(|id| state.game.map().node(id))
        .or_else(|| state.game.map().node(&state.game.position))
        .and_then(|n| n.building.as_ref())
        .map_or(navigation_height, |b| b.roof_z + 6.);
    if travelling && let Some(position) = motion.as_ref().and_then(|m| m.position) {
        cam.focus_height = position.z;
    }
}
