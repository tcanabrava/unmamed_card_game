//! The hand, persistent card animation and pile interface.
use crate::prelude::*;
pub struct CardsPlugin;
impl Plugin for CardsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<CardPoses>()
            .init_resource::<PileBrowser>()
            .add_systems(
                Update,
                handle_pile_clicks
                    .in_set(UiStage::Input)
                    .before(handle_clicks)
                    .before(handle_keys),
            )
            .add_systems(Update, render_pile_browser.in_set(UiStage::Dialogs))
            .add_systems(Update, crate::card_gallery::animate.after(render_pile_browser))
            .add_systems(
                Update,
                rebuild_hand
                    .in_set(UiStage::Panels)
                    .after(rebuild_ui)
                    .after(crate::battle_view::battle_stage),
            )
            .add_systems(
                Update,
                (
                    spread_map_hand,
                    animate_cards,
                    animate_departing_cards,
                    crate::map_card_fx::animate,
                )
                    .chain()
                    .in_set(UiStage::Presentation),
            );
    }
}
#[derive(Component)]
struct HandRoot;
fn rebuild_hand(
    mut commands: Commands,
    state: Res<UiState>,
    mut motion: ResMut<CardPoses>,
    play: Option<Res<crate::map_card_fx::MapPlay>>,
    previous_fx: Query<Entity, With<crate::map_card_fx::Flight>>,
    reduced: Res<ht_battle_view::ReducedMotion>,
    assets: Res<AssetServer>,
    travel: Option<Res<TravelMotion>>,
    fonts: Option<Res<Fonts>>,
    window: Single<&Window>,
    roots: Query<Entity, With<HandRoot>>,
    mut previous: Local<String>,
    playback: Option<Res<crate::battle_feedback::BattlePlayback>>,
) {
    let Some(fonts) = fonts else {
        return;
    };
    // Keep the current hand until the reply and any finishing blow have landed.
    if playback.as_ref().is_some_and(|p| p.hold_hand())
        || (matches!(state.game.phase, Phase::Encounter(_)) && travel.is_some_and(|m| m.busy()))
    {
        return;
    }
    let size = Vec2::new(window.width(), window.height());
    // Hide the raised, gold selection during rehearsal. Keep it in UiState
    // so releasing Shift restores the exact card the player was inspecting.
    let picked = state
        .picked
        .filter(|_| !playback.as_ref().is_some_and(|p| p.rehearsal.is_some()));
    // Nobody to argue with yet.
    let waiting = opening(&state).is_some();
    let key = format!(
        "{:?}",
        (
            waiting,
            Arc::as_ptr(&state.data) as usize,
            state.game.seed,
            &state.game.phase,
            &state.game.hand,
            picked,
            &state.selected,
            size,
            (
                state.game.deck.draw.len(),
                state.game.deck.discard.len(),
                state.game.revealed_draw_cards().len()
            )
        )
    );
    if *previous == key && play.is_none() {
        return;
    }
    *previous = key;
    if let Some(play) = play {
        commands.remove_resource::<crate::map_card_fx::MapPlay>();
        for entity in &previous_fx {
            commands.entity(entity).despawn();
        }
        play.show(
            &mut commands,
            &state,
            &fonts,
            &assets,
            &mut motion,
            size,
            reduced.0,
        );
    } else {
        departing_cards(
            &mut commands,
            &fonts,
            &state,
            &motion,
            size,
            playback.as_ref().and_then(|p| p.departing_play()),
        );
    }
    for root in &roots {
        commands.entity(root).despawn();
    }
    if waiting {
        return;
    }
    commands
        .spawn((
            HandRoot,
            Node {
                width: Val::Percent(100.),
                height: Val::Percent(100.),
                ..default()
            },
            GlobalZIndex(10),
            Pickable::IGNORE,
        ))
        .with_children(|root| {
            hand_fan(root, &fonts, &state, size, &motion, picked);
            pile_stacks(root, &fonts, &state);
        });
}
