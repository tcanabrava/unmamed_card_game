//! Mouse and keyboard: UI clicks, hover effects, map clicks / drags / wheel.

use crate::prelude::*;

/// Finds the nearest entity (self or ancestor) that has component `C`.
pub(crate) fn find_up<C: Component>(
    mut e: Entity,
    with: &Query<&C>,
    parents: &Query<&ChildOf>,
) -> Option<Entity> {
    for _ in 0..16 {
        if with.get(e).is_ok() {
            return Some(e);
        }
        e = parents.get(e).ok()?.parent();
    }
    None
}

pub(crate) fn handle_clicks(
    mut presses: MessageReader<PointerPress>,
    actions: Query<&UiAction>,
    run_actions: Query<&RunAction>,
    parents: Query<&ChildOf>,
    mut state: ResMut<UiState>,
    playback: Option<Res<crate::battle_feedback::BattlePlayback>>,
    mut chooser: ResMut<RunChooser>,
    mut exploration: ResMut<Exploration>,
    mut presentation: Option<ResMut<Presentation>>,
    session: Res<SaveSession>,
    browser: Option<Res<PileBrowser>>,
    mut cam: ResMut<CameraControl>,
    mut history: Option<ResMut<HistoryView>>,
    motion: Option<Res<TravelMotion>>,
) {
    if playback.as_ref().is_some_and(|p| p.busy())
        || motion.as_ref().is_some_and(|m| m.busy())
        || presentation.as_ref().is_some_and(|p| p.busy())
    {
        return;
    }
    if browser.as_ref().is_some_and(|p| p.open.is_some()) {
        presses.clear();
        return;
    }
    // One action per frame: the UI is rebuilt right after, so later presses
    // this frame would point at stale buttons.
    let mut action = None;
    let mut run_action = None;
    let mut right_click = false;
    for press in presses.read() {
        if press.button == PointerButton::Secondary {
            right_click = true;
        }
        if press.button != PointerButton::Primary || action.is_some() || run_action.is_some() {
            continue;
        }
        if let Some(e) = find_up(press.entity, &run_actions, &parents) {
            run_action = run_actions.get(e).ok().copied();
        } else if let Some(e) = find_up(press.entity, &actions, &parents) {
            action = actions.get(e).ok().cloned();
        }
    }
    if let Some(action) = run_action {
        chooser.consume_keys = true;
        if matches!(action, RunAction::History) {
            if !chooser.open
                && let Some(history) = history.as_mut()
            {
                history.expanded = !history.expanded;
                state.dirty = true;
            }
        } else if matches!(action, RunAction::Save) {
            if !chooser.open {
                let result = session.save(&state, &exploration, &cam);
                state.notice(match result {
                    Ok(()) => msg("ui-run-saved"),
                    Err(e) => msg("save-failed").arg("error", e),
                });
                state.dirty = true;
            }
        } else if matches!(action, RunAction::Resume) {
            if chooser.open {
                match session.resume(&mut state, &mut exploration, &mut cam) {
                    Ok(()) => {
                        chooser.open = false;
                        chooser.has_run = true;
                        if let Some(p) = presentation.as_mut() {
                            **p = Presentation::for_game(&state.game);
                        }
                        state.notice(msg("ui-saved-run-resumed"));
                    }
                    Err(e) => chooser.show_error(e),
                }
            } else {
                chooser.show_resume(&state);
                cam.press = None;
                cam.target = None;
            }
        } else {
            if chooser.apply(
                action,
                &mut state,
                &mut exploration,
                ht_core::assets::time_seed(),
            ) {
                let zoom = cam.zoom;
                *cam = CameraControl { zoom, ..default() };
            }
        }
    } else if !chooser.open {
        if let Some(action) = action {
            if matches!(action, UiAction::NewGame) {
                chooser.has_run = true;
                chooser.show_home(&state);
                chooser.consume_keys = true;
                cam.press = None;
                cam.last_cursor = None;
                cam.pan = Vec2::ZERO;
                cam.target = None;
            } else if matches!(action, UiAction::ToggleMenu) {
                if let Some(history) = history.as_mut() {
                    history.menu_open = !history.menu_open;
                }
                state.dirty = true;
            } else {
                state.dispatch(action);
            }
        } else if right_click && state.picked.is_some() {
            state.picked = None;
            state.dirty = true;
        }
    }
}

pub(crate) fn handle_keys(
    keys: Res<ButtonInput<KeyCode>>,
    motion: Option<Res<TravelMotion>>,
    mut history: Option<ResMut<HistoryView>>,
    mut state: ResMut<UiState>,
    playback: Option<Res<crate::battle_feedback::BattlePlayback>>,
    mut chooser: ResMut<RunChooser>,
    presentation: Option<Res<Presentation>>,
    session: Res<SaveSession>,
    mut browser: Option<ResMut<PileBrowser>>,
    exploration: Res<Exploration>,
    mut cam: ResMut<CameraControl>,
) {
    if keys.just_pressed(KeyCode::Escape)
        && history.as_ref().is_some_and(|history| history.menu_open)
    {
        if let Some(history) = history.as_mut() {
            history.menu_open = false;
        }
        state.dirty = true;
        return;
    }

    if playback.as_ref().is_some_and(|p| p.busy())
        || motion.as_ref().is_some_and(|m| m.busy())
        || presentation.as_ref().is_some_and(|p| p.busy())
    {
        return;
    }
    if let Some(browser) = browser.as_mut() {
        if browser.consume_keys {
            browser.consume_keys = false;
            return;
        }
        if browser.open.is_some() {
            if keys.just_pressed(KeyCode::Escape) {
                browser.open = None;
            }
            return;
        }
    }
    if chooser.consume_keys {
        chooser.consume_keys = false;
        return;
    }
    if chooser.open {
        if keys.just_pressed(KeyCode::Escape) {
            chooser.back();
        }
        return;
    }
    if keys.just_pressed(KeyCode::F5) {
        let result = session.save(&state, &exploration, &cam);
        state.notice(match result {
            Ok(()) => msg("ui-run-saved"),
            Err(e) => msg("save-failed").arg("error", e),
        });
        state.dirty = true;
        return;
    }
    if keys.just_pressed(KeyCode::KeyN) || keys.just_pressed(KeyCode::F9) {
        chooser.has_run = true;
        if keys.just_pressed(KeyCode::F9) {
            chooser.show_resume(&state);
        } else {
            chooser.show_home(&state);
        }
        cam.press = None;
        cam.last_cursor = None;
        cam.pan = Vec2::ZERO;
        cam.target = None;
        return;
    }
    if story_active(&state.game) {
        if keys.just_pressed(KeyCode::Enter) || keys.just_pressed(KeyCode::Space) {
            state.dispatch(UiAction::StoryNext);
        }
        return;
    }
    let digits = [
        KeyCode::Digit1,
        KeyCode::Digit2,
        KeyCode::Digit3,
        KeyCode::Digit4,
        KeyCode::Digit5,
        KeyCode::Digit6,
        KeyCode::Digit7,
        KeyCode::Digit8,
        KeyCode::Digit9,
    ];
    if keys.just_pressed(KeyCode::Escape) && state.inspected.is_some() {
        state.dispatch(UiAction::CloseInspection);
    }
    if keys.just_pressed(KeyCode::KeyC) {
        state.recenter = true;
    }
    if keys.just_pressed(KeyCode::Escape) && state.picked.is_some() {
        state.picked = None;
        state.dirty = true;
        return;
    }
    if keys.just_pressed(KeyCode::Equal) || keys.just_pressed(KeyCode::NumpadAdd) {
        cam.zoom = (cam.zoom / 1.25).clamp(MIN_ZOOM, MAX_ZOOM);
    }
    if keys.just_pressed(KeyCode::Minus) || keys.just_pressed(KeyCode::NumpadSubtract) {
        cam.zoom = (cam.zoom * 1.25).clamp(MIN_ZOOM, MAX_ZOOM);
    }
    let digit = digits.iter().position(|k| keys.just_pressed(*k));
    let enter = keys.just_pressed(KeyCode::Enter) && state.picked.is_some();
    let action = match &state.game.phase {
        Phase::Encounter(enc)
            if !enc.rolled
                && (keys.just_pressed(KeyCode::Enter) || keys.just_pressed(KeyCode::Space)) =>
        {
            Some(UiAction::RollBattle)
        }
        _ if enter => Some(UiAction::PlayPicked),
        Phase::Bus if keys.just_pressed(KeyCode::Space) => Some(UiAction::RollBus),
        Phase::Encounter(_) if keys.just_pressed(KeyCode::KeyP) => Some(UiAction::Pass),
        Phase::Encounter(_) if keys.just_pressed(KeyCode::KeyF) => Some(UiAction::Flee),
        Phase::Node
            if state
                .inspected
                .as_deref()
                .is_none_or(|id| id == state.game.position) =>
        {
            digit.map(UiAction::NodeOption)
        }
        Phase::Draft { .. } => digit.map(UiAction::Draft),
        Phase::FinalExam(_) => digit.map(UiAction::Answer),
        Phase::GameOver { .. } if keys.just_pressed(KeyCode::KeyN) => Some(UiAction::NewGame),
        _ => None,
    };
    if let Some(a) = action {
        state.dispatch(a);
    }
}

/// Is the mouse over a UI panel/card (rather than the bare map)?
pub(crate) fn pointer_over_ui(hover: &HoverMap, ui_nodes: &Query<(), With<Node>>) -> bool {
    hover
        .get(&PointerId::Mouse)
        .is_some_and(|hits| hits.keys().any(|e| ui_nodes.get(*e).is_ok()))
}

/// The map node closest to `p`, if it is close enough to count as "on" it.
#[cfg(test)]
pub(crate) fn node_at(
    state: &UiState,
    exploration: &Exploration,
    terrain: &TerrainCache,
    p: Vec2,
    zoom: f32,
) -> Option<String> {
    let reach = 22.0 * zoom.max(1.0);
    let reachable: BTreeSet<_> = state
        .game
        .destinations()
        .into_iter()
        .map(|(id, _)| id)
        .collect();
    state
        .game
        .map()
        .nodes
        .iter()
        .filter(|n| map_place_visible(state, n, exploration, terrain))
        .filter(|n| {
            exploration.known(map_point(n, &terrain))
                || n.id == state.game.map().exit
                || state.game.student.home.as_deref() == Some(&n.id)
                || state.inspected.as_deref() == Some(&n.id)
                || reachable.contains(&n.id)
        })
        .filter(|n| {
            node_role(state, n, exploration, terrain, reachable.contains(&n.id))
                .marker_visible(zoom)
        })
        .map(|n| (map_point(n, &terrain).distance(p), n))
        .filter(|(d, _)| *d < reach)
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, n)| n.id.clone())
}

/// Mouse on the bare map: wheel zooms, dragging pans, a click travels.
#[allow(clippy::too_many_arguments)]
pub(crate) fn handle_map_mouse(
    mut state: ResMut<UiState>,
    playback: Option<Res<crate::battle_feedback::BattlePlayback>>,
    terrain: Res<TerrainCache>,
    exploration: Res<Exploration>,
    mut cam: ResMut<CameraControl>,
    buttons: Res<ButtonInput<MouseButton>>,
    mut wheel: MessageReader<MouseWheel>,
    hover: Res<HoverMap>,
    ui_nodes: Query<(), With<Node>>,
    window: Single<&Window>,
    camera: Single<(&Camera, &GlobalTransform), With<CityCamera>>,
) {
    if playback.as_ref().is_some_and(|p| p.busy())
        || matches!(state.game.phase, Phase::Encounter(_))
    {
        return;
    }
    let navigation_height = terrain.navigation_height.max(MAP_HEIGHT);
    let over_ui = pointer_over_ui(&hover, &ui_nodes);
    let cursor = window.cursor_position();
    for ev in wheel.read() {
        if over_ui {
            continue;
        }
        let lines = match ev.unit {
            MouseScrollUnit::Line => ev.y,
            MouseScrollUnit::Pixel => ev.y / 40.0,
        };
        cam.zoom_target = Some(
            (cam.zoom_target.unwrap_or(cam.zoom) * 1.15f32.powf(-lines)).clamp(MIN_ZOOM, MAX_ZOOM),
        );
    }

    let any = [MouseButton::Left, MouseButton::Right, MouseButton::Middle];
    if buttons.any_just_pressed(any)
        && !over_ui
        && let Some(c) = cursor
    {
        cam.press = Some((c, false));
    }
    if let (Some((start, dragging)), Some(c)) = (cam.press, cursor) {
        let dragging = dragging || start.distance(c) > 6.0;
        cam.press = Some((start, dragging));
        if dragging && let Some(last) = cam.last_cursor {
            let (camera, tf) = *camera;
            let on_plane = |cursor| {
                let ray = camera.viewport_to_world(tf, cursor).ok()?;
                let distance = ray
                    .intersect_plane(Vec3::Z * navigation_height, InfinitePlane3d::new(Vec3::Z))?;
                Some(ray.get_point(distance).truncate())
            };
            cam.target = None;
            // Screen y is down, world y is up.
            if let (Some(previous), Some(current)) = (on_plane(last), on_plane(c)) {
                cam.pan += previous - current;
            }
        }
    }
    if !over_ui
        && buttons.just_released(MouseButton::Left)
        && let Some((_, false)) = cam.press
    {
        // A click (not a drag) on the bare map.
        let (camera, tf) = *camera;
        if let Some(p) = window.cursor_position() {
            if let Some(node) =
                node_at_screen(&state, &exploration, &terrain, p, cam.zoom, camera, tf)
            {
                state.dispatch(UiAction::Inspect(node));
            } else if state.inspected.take().is_some() {
                state.touch();
            }
        }
    }
    if !buttons.any_pressed(any) {
        cam.press = None;
    }
    cam.last_cursor = cursor;
}

#[allow(clippy::type_complexity)]
pub(crate) fn handle_hover(
    mut over: MessageReader<PointerOver>,
    mut out: MessageReader<PointerOut>,
    hoverables: Query<&Hoverable>,
    fan: Query<&CardTween>,
    parents: Query<&ChildOf>,
    mut colors: Query<(&Hoverable, &mut BackgroundColor)>,
    mut cards: Query<(&mut FanCard, &mut ZIndex)>,
) {
    let events: Vec<(Entity, bool)> = out
        .read()
        .map(|e| (e.entity, false))
        .chain(over.read().map(|e| (e.entity, true)))
        .collect();
    for (ev, on) in events {
        if let Some(e) = find_up(ev, &hoverables, &parents)
            && let Ok((h, mut bg)) = colors.get_mut(e)
        {
            bg.0 = if on { h.hover } else { h.base };
        }
        if let Some(e) = find_up(ev, &fan, &parents)
            && let Ok((mut f, mut z)) = cards.get_mut(e)
        {
            f.hovered = on;
            z.0 = if on { 1000 } else { f.z };
        }
    }
}

/// Hit testing uses the same roof-level projection as the marker and its label.
pub(crate) fn node_at_screen(
    state: &UiState,
    exploration: &Exploration,
    terrain: &TerrainCache,
    p: Vec2,
    zoom: f32,
    camera: &Camera,
    tf: &GlobalTransform,
) -> Option<String> {
    let reachable: BTreeSet<_> = state
        .game
        .destinations()
        .into_iter()
        .map(|(id, _)| id)
        .collect();
    state
        .game
        .map()
        .nodes
        .iter()
        .filter(|n| map_place_visible(state, n, exploration, terrain))
        .filter(|n| {
            exploration.known(map_point(n, terrain))
                || n.id == state.game.map().exit
                || state.game.student.home.as_deref() == Some(&n.id)
                || state.inspected.as_deref() == Some(&n.id)
                || reachable.contains(&n.id)
        })
        .filter(|n| {
            node_role(state, n, exploration, terrain, reachable.contains(&n.id))
                .marker_visible(zoom)
        })
        .filter_map(|n| {
            let height = if exploration.known(map_point(n, terrain)) {
                n.building
                    .as_ref()
                    .map_or(terrain.navigation_height.max(MAP_HEIGHT), |b| b.roof_z + 6.)
            } else {
                terrain.navigation_height.max(MAP_HEIGHT)
            };
            let role = node_role(state, n, exploration, terrain, reachable.contains(&n.id));
            let extra = n.id == state.game.position
                && exploration.visible(map_point(n, terrain))
                && (state.game.node_enemies.contains_key(&n.id)
                    || state.game.police == n.id
                    || matches!(state.game.phase, Phase::Encounter(_)));
            let rect = marker_hit_rect(
                camera,
                tf,
                map_point(n, terrain).extend(height),
                role,
                extra,
            )?;
            rect.contains(p)
                .then_some((rect.center().distance(p), n.id.clone()))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, id)| id)
}
