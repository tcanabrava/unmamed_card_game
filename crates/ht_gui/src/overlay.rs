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
            if matches!(g.phase, Phase::Encounter(_) | Phase::FinalExam(_)) {
                16.
            } else {
                ((size.x - RIGHT) - width) / 2.0
            },
        ),
        top: Val::Px(TOP + 20.0),
        width: Val::Px(width),
        flex_direction: FlexDirection::Column,
        padding: UiRect::all(Val::Px(18.0)),
        row_gap: Val::Px(10.0),
        border: UiRect::all(Val::Px(2.0)),
        border_radius: BorderRadius::all(Val::Px(12.0)),
        ..default()
    };
    let bundle = (
        panel,
        BackgroundColor(Color::srgb(0.05, 0.05, 0.07)),
        BorderColor::all(pal.accent),
    );

    match &g.phase {
        Phase::Encounter(enc) => {
            let enemy = &state.data.enemies[&enc.enemy];
            let intent = &state.data.enemy_cards[&enc.intent];
            root.spawn(bundle).with_children(|p| {
                p.spawn(bold(
                    fonts,
                    msg("encounter-enemy")
                        .arg("name", content("enemy", &enc.enemy, "name", &enemy.name)),
                    24.0,
                    BAD,
                ));
                p.spawn(text(
                    fonts,
                    content("enemy", &enc.enemy, "text", &enemy.text),
                    13.0,
                    DIM,
                ));

                p.spawn(bold(
                    fonts,
                    msg("encounter-stats")
                        .arg("resolve", enc.resolve.max(0))
                        .arg("max-resolve", enemy.resolve)
                        .arg(
                            "resolve-pips",
                            pips(enc.resolve.max(0), enemy.resolve, '■', '□'),
                        )
                        .arg("patience", enc.patience.max(0))
                        .arg("max-patience", enemy.patience)
                        .arg(
                            "patience-pips",
                            pips(enc.patience.max(0), enemy.patience, '●', '○'),
                        ),
                    16.0,
                    TEXT,
                ));
                p.spawn((
                    Node {
                        flex_direction: FlexDirection::Column,
                        padding: UiRect::all(Val::Px(10.0)),
                        row_gap: Val::Px(4.0),
                        border_radius: BorderRadius::all(Val::Px(8.0)),
                        ..default()
                    },
                    BackgroundColor(Color::srgb(0.25, 0.08, 0.08)),
                ))
                .with_children(|i| {
                    i.spawn(bold(
                        fonts,
                        msg("encounter-intent").arg(
                            "intent",
                            content("intent", &enc.intent, "name", &intent.name),
                        ),
                        16.0,
                        TEXT,
                    ));
                    i.spawn(text(
                        fonts,
                        content("intent", &enc.intent, "text", &intent.text),
                        13.0,
                        TEXT,
                    ));
                    i.spawn(bold(
                        fonts,
                        msg("encounter-hit").arg("effects", effects_text(&intent.effects)),
                        13.0,
                        BAD,
                    ));
                });
                if let Some(r) = &enc.last_roll {
                    let optional = |id: &str, amount: i32| {
                        if amount == 0 {
                            UiText::Raw(String::new())
                        } else {
                            msg(id).arg("bonus", signed(amount))
                        }
                    };
                    let s = msg("encounter-last-roll")
                        .arg("roll", r.roll)
                        .arg("modifiers", optional("roll-modifiers", r.modifiers))
                        .arg(
                            "counter",
                            optional(
                                "roll-counter",
                                if r.counter {
                                    state.data.config.counter_bonus
                                } else {
                                    0
                                },
                            ),
                        )
                        .arg(
                            "system",
                            optional(
                                "roll-system",
                                r.system_modifier
                                    .as_ref()
                                    .map_or(0, |m| state.data.system_cards[m].amount),
                            ),
                        )
                        .arg("total", r.total)
                        .arg("difficulty", r.difficulty);
                    p.spawn(bold(fonts, s, 18.0, if r.success { GOOD } else { BAD }));
                }
                if !state.selected.is_empty() {
                    let names = text_list(state.selected.iter().map(|i| {
                        content(
                            "card",
                            &g.hand[*i],
                            "name",
                            &state.data.cards[&g.hand[*i]].name,
                        )
                    }));
                    p.spawn(text(
                        fonts,
                        msg("encounter-selected-modifiers")
                            .arg("count", state.selected.len())
                            .arg("limit", state.data.config.max_modifiers)
                            .arg("names", names),
                        13.0,
                        GOLD,
                    ));
                }
                p.spawn(Node {
                    column_gap: Val::Px(10.0),
                    row_gap: Val::Px(8.0),
                    flex_wrap: FlexWrap::Wrap,
                    ..default()
                })
                .with_children(|b| {
                    if let Some(i) = state.picked
                        && let Some(id) = g.hand.get(i)
                    {
                        let card = &state.data.cards[id];
                        let label = match card.kind {
                            CardKind::Modifier => msg("card-remove")
                                .arg("card", content("card", id, "name", &card.name)),
                            CardKind::Help => msg("card-use-help")
                                .arg("card", content("card", id, "name", &card.name)),
                            CardKind::Action => msg("card-use-action")
                                .arg("card", content("card", id, "name", &card.name)),
                        };
                        button(b, fonts, &label, Some(UiAction::PlayPicked));
                    }
                    button(b, fonts, msg("ui-pass"), Some(UiAction::Pass));
                    button(b, fonts, msg("ui-flee"), Some(UiAction::Flee));
                });
                let destination = place_name(g, &g.previous);
                p.spawn(text(
                    fonts,
                    msg("encounter-retreat").arg("place", destination),
                    12.0,
                    DIM,
                ));
            });
        }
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
                        card_widget(r, fonts, state, c, UiAction::Draft(i));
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
                    pal.accent,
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
                    TEXT,
                ));
                p.spawn(bold(
                    fonts,
                    msg("quoted-text").arg("text", memory_text(g, &exam.question)),
                    18.0,
                    TEXT,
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
                    DIM,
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
                    if won { GOOD } else { BAD },
                ));
                let line =
                    msg(if won { "ending-won" } else { "ending-lost" }).arg("rounds", g.round);
                p.spawn(text(fonts, line, 16.0, TEXT));
                let ending_text = state
                    .data
                    .endings
                    .iter()
                    .find(|e| e.text == *ending)
                    .map_or_else(
                        || UiText::from(ending.clone()),
                        |e| content("ending", &e.id, "text", ending),
                    );
                p.spawn(bold(fonts, ending_text, 18., TEXT));
                p.spawn(text(
                    fonts,
                    msg("ending-seed").arg("seed", g.seed.to_string()),
                    12.0,
                    DIM,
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
