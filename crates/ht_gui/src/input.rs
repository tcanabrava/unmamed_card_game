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
    mut commands: Commands,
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
    if playback.as_ref().is_some_and(|p| p.rehearsal.is_some()) {
        presses.clear();
        return;
    }
    if playback.as_ref().is_some_and(|p| p.busy())
        || motion.as_ref().is_some_and(|m| m.busy())
        || presentation.as_ref().is_some_and(|p| p.busy())
    {
        presses.clear();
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
                crate::map_card_fx::dispatch(&mut commands, &mut state, action);
            }
        } else if right_click && state.picked.is_some() {
            state.picked = None;
            state.dirty = true;
        }
    }
}

pub(crate) fn handle_keys(
    mut commands: Commands,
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
    intro: Option<Res<OpeningCamera>>,
) {
    if playback.as_ref().is_some_and(|p| p.rehearsal.is_some()) {
        return;
    }
    if browser.as_mut().is_some_and(|b| b.handle_keys(&keys, &state.game)) {
        return;
    }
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
        || presentation.as_ref().is_some_and(|p| p.busy())
    {
        return;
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
    if keys.just_pressed(KeyCode::Escape)
        && state.inspected.is_none()
        && matches!(opening(&state), Some(Opening::Station | Opening::City | Opening::Rooms))
    {
        // Seen it: the whole map at once.
        state.skip_opening = true;
        state.game.story_page = 3;
        state.touch();
        return;
    }
    // This press only ends the camera move.
    if intro.is_some_and(|i| i.flying()) {
        return;
    }
    let travelling = motion.as_ref().is_some_and(|m| m.busy());
    if travelling || !story_active(&state.game) {
        if keys.just_pressed(KeyCode::Equal) || keys.just_pressed(KeyCode::NumpadAdd) {
            cam.zoom_target = None;
            cam.zoom = (cam.zoom / 1.25).clamp(MIN_ZOOM, MAX_ZOOM);
        }
        if keys.just_pressed(KeyCode::Minus) || keys.just_pressed(KeyCode::NumpadSubtract) {
            cam.zoom_target = None;
            cam.zoom = (cam.zoom * 1.25).clamp(MIN_ZOOM, MAX_ZOOM);
        }
    }
    if travelling {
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
    let digit = hand_digit(&keys);
    let action = match &state.game.phase {
        Phase::Encounter(_) => battle_shortcut(&state, &keys),
        // reward::input and store_view::input handle inspection and confirmation.
        Phase::Draft { .. } | Phase::Store => None,
        Phase::Move { .. }
            if keys.just_pressed(KeyCode::Enter) && travel_target(&state).is_some() =>
        {
            travel_target(&state).map(UiAction::Travel)
        }
        _ if keys.just_pressed(KeyCode::Enter) && state.picked.is_some() => {
            Some(UiAction::PlayPicked)
        }
        Phase::Bus if keys.just_pressed(KeyCode::Space) => Some(UiAction::RollBus),
        Phase::Node
            if state
                .inspected
                .as_deref()
                .is_none_or(|id| id == state.game.position) =>
        {
            digit.map(UiAction::NodeOption)
        }
        Phase::FinalExam(_) => digit.map(UiAction::Answer),
        Phase::GameOver { .. } if keys.just_pressed(KeyCode::KeyN) => Some(UiAction::NewGame),
        _ => None,
    };
    if let Some(a) = action {
        crate::map_card_fx::dispatch(&mut commands, &mut state, a);
    }
}

/// The chosen stop, if the student can go there now.
fn travel_target(state: &UiState) -> Option<String> {
    let id = state.inspected.as_ref().filter(|id| **id != state.game.position)?;
    let reachable = state.game.destinations().iter().any(|(stop, _)| stop == id);
    reachable.then(|| id.clone())
}

pub(crate) fn hand_digit(keys: &ButtonInput<KeyCode>) -> Option<usize> {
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
    digits.iter().position(|k| keys.just_pressed(*k))
}

/// Campaign and standalone practice share combat keys. Selecting a card is
/// always safe, even when it would spend the final action.
pub(crate) fn battle_shortcut(state: &UiState, keys: &ButtonInput<KeyCode>) -> Option<UiAction> {
    let Phase::Encounter(enc) = &state.game.phase else {
        return None;
    };
    if keys.just_pressed(KeyCode::Enter) && state.picked.is_some() {
        return (enc.cards_left > 0).then_some(UiAction::PlayPicked);
    }
    if !enc.opening_locked
        && (keys.just_pressed(KeyCode::Space) || keys.just_pressed(KeyCode::Enter))
    {
        return Some(UiAction::RollBattle);
    }
    if keys.just_pressed(KeyCode::KeyP) {
        return Some(UiAction::Pass);
    }
    if keys.just_pressed(KeyCode::KeyF) {
        return Some(UiAction::Flee);
    }
    if keys.just_pressed(KeyCode::Tab)
        && matches!(&state.game.phase, Phase::Encounter(e) if e.is_pair())
    {
        return Some(UiAction::Aim);
    }
    hand_digit(keys)
        .filter(|&i| i < state.game.hand.len() && state.picked != Some(i))
        .map(UiAction::Hand)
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

/// Tells `ht_map_view` whether the bare map may react to the mouse now.
pub(crate) fn describe_map_pointer(
    state: Res<UiState>,
    playback: Option<Res<crate::battle_feedback::BattlePlayback>>,
    motion: Res<TravelMotion>,
    chooser: Res<RunChooser>,
    presentation: Option<Res<Presentation>>,
    browser: Option<Res<PileBrowser>>,
    hover: Res<HoverMap>,
    ui_nodes: Query<(), With<Node>>,
    mut pointer: ResMut<MapPointer>,
) {
    let travelling = motion.busy();
    pointer.enabled = !chooser.open
        && !playback.as_ref().is_some_and(|p| p.busy())
        && !presentation.as_ref().is_some_and(|p| p.busy())
        && !browser.as_ref().is_some_and(|p| p.open.is_some())
        && (travelling
            || (!story_active(&state.game)
                && !matches!(state.game.phase, Phase::Encounter(_) | Phase::FinalExam(_))));
    pointer.zoom_only = travelling;
    pointer.over_ui = pointer_over_ui(&hover, &ui_nodes);
}

/// A click (not a drag) on the bare map inspects the place under it.
pub(crate) fn handle_map_click(
    mut state: ResMut<UiState>,
    pointer: Res<MapPointer>,
    scene: Res<MapScene>,
    cam: Res<CameraControl>,
    camera: Single<(&Camera, &GlobalTransform), With<CityCamera>>,
) {
    let Some(p) = pointer.clicked else {
        return;
    };
    let (camera, tf) = *camera;
    if let Some(node) = crate::pawns::pick_place(&scene, &state, p, cam.zoom, camera, tf) {
        state.dispatch(UiAction::Inspect(node.to_string()));
    } else if state.inspected.take().is_some() {
        state.touch();
    }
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

#[cfg(test)]
pub(crate) fn test_press(entity: Entity) -> PointerPress {
    PointerPress {
        entity,
        pointer: bevy::picking::events::Pointer::new(
            PointerId::Mouse,
            bevy::picking::pointer::Location {
                target: bevy::camera::NormalizedRenderTarget::None {
                    width: 1,
                    height: 1,
                },
                position: Vec2::ZERO,
            },
        ),
        button: PointerButton::Primary,
        hit: bevy::picking::backend::HitData {
            camera: Entity::PLACEHOLDER,
            depth: 0.,
            position: None,
            normal: None,
            extra: None,
        },
        count: 1,
    }
}
