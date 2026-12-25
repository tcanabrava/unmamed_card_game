//! The panel over the map: encounters, card draft, Final Exam, ending.

use crate::prelude::*;

pub(crate) fn overlay(
    root: &mut ChildSpawnerCommands,
    fonts: &Fonts,
    state: &UiState,
    size: Vec2,
    pal: &Palette,
) {
    let g = &state.game;
    let width = (if matches!(g.phase, Phase::Encounter(_) | Phase::FinalExam(_)) {
        520.0_f32
    } else {
        640.0
    })
    .min(size.x - RIGHT - 40.0);
    let panel = Node {
        position_type: PositionType::Absolute,
        left: Val::Px(
            if matches!(g.phase, Phase::Encounter(_)) {
                16.
            } else if matches!(g.phase, Phase::FinalExam(_)) {
                // Between the student and the jury, on the blackboard.
                (size.x - width) / 2.0
            } else {
                ((size.x - RIGHT) - width) / 2.0
            },
        ),
        top: Val::Px(TOP + 20.0),
        width: Val::Px(width),
        flex_direction: FlexDirection::Column,
        padding: UiRect::all(Val::Px(18.0)),
        row_gap: Val::Px(10.0),
        border: UiRect::all(Val::Px(3.0)),
        border_radius: BorderRadius::all(Val::Px(12.0)),
        ..default()
    };
    let bundle = (
        panel,
        framed(),
        MapUiBlocker,
    );

    match &g.phase {
        Phase::Draft { choices } => {
            let width = (choices.len() as f32 * (CARD_W + 12.0) + 40.0).max(width);
            let mut b = bundle;
            b.0.width = Val::Px(width);
            b.0.left = Val::Px((((size.x - RIGHT) - width) / 2.0).max(10.0));
            root.spawn(b).with_children(|p| {
                p.spawn(bold(fonts, msg("ui-chapter-cleared"), 24.0, pal.accent));
                p.spawn(text(
                    fonts,
                    msg("ui-choose-one-card-to-take-with-you"),
                    14.0,
                    TEXT,
                ));
                p.spawn(Node {
                    column_gap: Val::Px(12.0),
                    ..default()
                })
                .with_children(|r| {
                    for (i, c) in choices.iter().enumerate() {
                        r.spawn(Node {
                            flex_direction: FlexDirection::Column,
                            row_gap: Val::Px(6.),
                            ..default()
                        })
                        .with_children(|slot| {
                            card_widget(slot, fonts, state, c, UiAction::Draft(i));
                            if g.deck_style.synergy(g.data.cards[c].battle) {
                                slot.spawn(bold(fonts, g.deck_style.name(), 14., GOLD));
                            }
                        });
                    }
                });
            });
        }
        Phase::FinalExam(exam) => {
            let cfg = &state.data.config.final_exam;
            root.spawn(bundle).with_children(|p| {
                p.spawn(bold(
                    fonts,
                    msg("exam-name").fallback(&cfg.name),
                    22.0,
                    TAB,
                ));
                p.spawn(text(
                    fonts,
                    msg("exam-stats")
                        .arg("resolve", pips(exam.resolve.max(0), cfg.resolve, '■', '□'))
                        .arg(
                            "patience",
                            pips(exam.patience.max(0), cfg.patience, '●', '○'),
                        ),
                    15.0,
                    PENCIL,
                ));
                p.spawn(bold(
                    fonts,
                    msg("quoted-text").arg("text", memory_text(g, &exam.question)),
                    20.0,
                    INK,
                ));
                for (i, o) in exam.options.iter().enumerate() {
                    button(
                        p,
                        fonts,
                        msg("numbered-choice")
                            .arg("number", i + 1)
                            .arg("choice", memory_text(g, o)),
                        Some(UiAction::Answer(i)),
                    );
                }
                p.spawn(text(
                    fonts,
                    msg("ui-only-one-of-these-really-happened-do-you-remember"),
                    12.0,
                    PENCIL,
                ));
            });
        }
        Phase::GameOver {
            cause,
            text: ending,
        } => {
            let won = *cause == ht_core::data::EndingCause::Graduated;
            root.spawn(bundle).with_children(|p| {
                p.spawn(bold(
                    fonts,
                    msg(format!("ending-{}", format!("{cause:?}").to_lowercase())),
                    30.0,
                    if won { GOOD_INK } else { BAD_INK },
                ));
                let line =
                    msg(if won { "ending-won" } else { "ending-lost" }).arg("rounds", g.round);
                p.spawn(text(fonts, line, 16.0, PENCIL));
                let ending_text = state
                    .data
                    .endings
                    .iter()
                    .find(|e| e.text == *ending)
                    .map_or_else(
                        || UiText::from(ending.clone()),
                        |e| content("ending", &e.id, "text", ending),
                    );
                p.spawn(bold(fonts, ending_text, 18., INK));
                p.spawn(text(
                    fonts,
                    msg("ending-seed").arg("seed", g.seed.to_string()),
                    12.0,
                    PENCIL,
                ));
                button(p, fonts, msg("ui-new-game-n"), Some(UiAction::NewGame));
            });
        }
        _ => {}
    }
}

#[derive(Component)]
pub(crate) struct EncounterOverlayRoot;
/// Card selection updates the encounter controls without recreating the HUD/history.
pub(crate) fn rebuild_encounter_overlay(
    mut commands: Commands,
    state: Res<UiState>,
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
    let pal = palette(&state.game.season().id);
    commands
        .spawn((
            EncounterOverlayRoot,
            GlobalZIndex(9),
            Node {
                width: Val::Percent(100.),
                height: Val::Percent(100.),
                ..default()
            },
            Pickable::IGNORE,
        ))
        .with_children(|root| {
            if !motion.as_ref().is_some_and(|m| m.busy()) {
                overlay(root, &fonts, &state, size, &pal);
            }
        });
}
