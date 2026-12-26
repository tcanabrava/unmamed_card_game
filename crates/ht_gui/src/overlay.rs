//! The panel over the map: the card draft and the stores.

use crate::prelude::*;

pub(crate) fn overlay(
    root: &mut ChildSpawnerCommands,
    fonts: &Fonts,
    state: &UiState,
    size: Vec2,
    selection: usize,
    counter: usize,
) {
    let g = &state.game;
    if let Phase::Draft { choices } = &g.phase {
        crate::reward::show(root, fonts, state, size, choices, selection);
    } else {
        crate::store_view::show(root, fonts, state, size, counter);
    }
}

#[derive(Component)]
pub(crate) struct EncounterOverlayRoot;
/// Card selection updates the encounter controls without recreating the HUD/history.
pub(crate) fn rebuild_encounter_overlay(
    mut commands: Commands,
    state: Res<UiState>,
    selection: Res<crate::reward::Focus>,
    counter: Res<crate::store_view::Focus>,
    motion: Option<Res<TravelMotion>>,
    fonts: Option<Res<Fonts>>,
    window: Single<&Window>,
    roots: Query<Entity, With<EncounterOverlayRoot>>,
    mut previous: Local<String>,
) {
    let Some(fonts) = fonts else {
        return;
    };
    let size = Vec2::new(window.width(), window.height());
    let key = format!(
        "{:?}",
        (
            Arc::as_ptr(&state.data) as usize,
            state.game.seed,
            state.game.round,
            &state.game.phase,
            &state.game.hand,
            (state.game.student.money, state.game.cards_removed),
            (selection.0, counter.0),
            state.picked,
            &state.selected,
            motion.as_ref().is_some_and(|m| m.busy()),
            size
        )
    );
    if *previous == key {
        return;
    }
    *previous = key;
    for entity in &roots {
        commands.entity(entity).despawn();
    }
    if matches!(state.game.phase, Phase::Encounter(_)) { return; }
    commands
        .spawn((
            EncounterOverlayRoot,
            GlobalZIndex(if matches!(state.game.phase, Phase::Draft { .. } | Phase::Store) { 550 } else { 9 }),
            Node {
                width: Val::Percent(100.),
                height: Val::Percent(100.),
                ..default()
            },
            Pickable::IGNORE,
        ))
        .with_children(|root| {
            if !motion.as_ref().is_some_and(|m| m.busy()) {
                overlay(root, &fonts, &state, size, selection.0, counter.0);
            }
        });
}
