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

/// The part of the window where a stop can stand with its label above it,
/// free of the status chips, the dice panel, the piles and the hand, or of
/// the friend's message on the first turn.
fn clear_area(window: Vec2, phase: &Phase, message: bool) -> Rect {
    let hand = if message {
        270.
    } else if matches!(phase, Phase::Move { .. }) {
        150.
    } else {
        250.
    };
    let min = Vec2::new(150., TOP + 150.);
    Rect {
        min,
        max: (window - Vec2::new(210., hand)).max(min + 80.),
    }
}

/// Where to look, and from how far, to have every point in the clear area.
/// Never comes closer than now.
pub(crate) fn frame(points: &[Vec2], clear: Rect, window: Vec2, zoom: f32, max_zoom: f32) -> (Vec2, f32) {
    let bounds = Rect::from_center_size(points[0], Vec2::ZERO);
    let bounds = points.iter().fold(bounds, |b, p| b.union_point(*p));
    let need = bounds.size() / clear.size();
    let zoom = zoom.max(need.x.max(need.y)).min(max_zoom);
    // Screens count down, the map counts up.
    let aside = (clear.center() - window / 2.) * Vec2::new(1., -1.);
    (bounds.center() - aside * zoom, zoom)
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
    view: Query<(&Camera, &GlobalTransform), With<CityCamera>>,
    window: Query<&Window>,
    mut seen: Local<(Option<String>, bool)>,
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
    // A newly chosen stop and a fresh roll both need the student in the
    // picture too: the walk between them is the decision.
    let moving = matches!(state.game.phase, Phase::Move { .. });
    let now = (state.inspected.clone(), moving);
    if terrain.bounds.is_some() && *seen != now {
        let changed = now.0.is_some() || moving && !seen.1;
        *seen = now;
        if changed
            && !travelling
            && let Ok(window) = window.single()
            && let Ok((camera, tf)) = view.single()
            && let Some(student) = state.game.map().node(&state.game.position)
        {
            let clear = clear_area(window.size(), &state.game.phase, dock_place(&state).is_some());
            let stop = state
                .inspected
                .as_deref()
                .and_then(|id| state.game.map().node(id));
            let points: Vec<Vec2> = std::iter::once(student)
                .chain(stop)
                .map(|node| map_point(node, &terrain))
                .collect();
            let height = terrain.navigation_height.max(MAP_HEIGHT);
            let shown = points.iter().all(|p| {
                camera
                    .world_to_viewport(tf, p.extend(height))
                    .is_ok_and(|p| clear.contains(p))
            });
            if !shown {
                let (focus, zoom) = frame(&points, clear, window.size(), cam.zoom, cam.max_zoom);
                cam.target = Some(focus);
                cam.zoom_target = Some(zoom);
                state.finder.focus = None;
            }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_walk_is_framed_clear_of_the_controls() {
        let window = Vec2::new(1280., 720.);
        for (phase, message) in
            [(Phase::Bus, false), (Phase::Move { steps: 3 }, false), (Phase::Move { steps: 3 }, true)]
        {
            let clear = clear_area(window, &phase, message);
            for points in [
                vec![Vec2::new(40., -900.)],
                vec![Vec2::new(-700., 300.), Vec2::new(900., -500.)],
                vec![Vec2::new(5., 5.), Vec2::new(25., 45.)],
            ] {
                let (focus, zoom) = frame(&points, clear, window, 0.8, 50.);
                assert!(zoom >= 0.8, "never closer than the player chose");
                for point in points {
                    let screen = window / 2. + (point - focus) / zoom * Vec2::new(1., -1.);
                    assert!(
                        clear.inflate(0.1).contains(screen),
                        "{screen} outside {clear:?}"
                    );
                }
            }
        }
    }
}
