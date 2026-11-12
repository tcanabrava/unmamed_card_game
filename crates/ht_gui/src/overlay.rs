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
    let width = 640.0_f32.min(size.x - RIGHT - 40.0);
    let panel = Node {
        position_type: PositionType::Absolute,
        left: Val::Px(((size.x - RIGHT) - width) / 2.0),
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
                p.spawn(bold(fonts, format!("⚔ {}", enemy.name), 24.0, BAD));
                p.spawn(text(fonts, enemy.text.clone(), 13.0, DIM));

                p.spawn(bold(
                    fonts,
                    format!(
                        "Resolve {}/{} {}    Patience {}/{} {}",
                        enc.resolve.max(0),
                        enemy.resolve,
                        pips(enc.resolve.max(0), enemy.resolve, '■', '□'),
                        enc.patience.max(0),
                        enemy.patience,
                        pips(enc.patience.max(0), enemy.patience, '●', '○')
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
                        format!("Intent: “{}”", intent.name),
                        16.0,
                        TEXT,
                    ));
                    i.spawn(text(fonts, intent.text.clone(), 13.0, TEXT));
                    i.spawn(bold(
                        fonts,
                        format!("If not blocked: {}", effects_text(&intent.effects)),
                        13.0,
                        BAD,
                    ));
                });
                if let Some(r) = &enc.last_roll {
                    let mut s = format!("Last roll: d20 {}", r.roll);
                    if r.modifiers != 0 {
                        s += &format!(" {:+} mods", r.modifiers);
                    }
                    if r.counter {
                        s += &format!(" {:+} counter", state.data.config.counter_bonus);
                    }
                    if let Some(m) = &r.system_modifier {
                        s += &format!(" {:+} System", state.data.system_cards[m].amount);
                    }
                    s += &format!(" = {} vs {}", r.total, r.difficulty);
                    p.spawn(bold(fonts, s, 18.0, if r.success { GOOD } else { BAD }));
                }
                if !state.selected.is_empty() {
                    let names: Vec<String> = state
                        .selected
                        .iter()
                        .map(|i| state.data.cards[&g.hand[*i]].name.clone())
                        .collect();
                    p.spawn(text(
                        fonts,
                        format!(
                            "Roll modifiers ({}/{}): {}",
                            names.len(),
                            state.data.config.max_modifiers,
                            names.join(", ")
                        ),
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
                            CardKind::Modifier => format!("Remove “{}”  [Enter]", card.name),
                            CardKind::Help => format!("Use “{}” · no roll  [Enter]", card.name),
                            CardKind::Action => format!("Answer with “{}”  [Enter]", card.name),
                        };
                        button(b, fonts, &label, Some(UiAction::PlayPicked));
                    }
                    button(b, fonts, "Pass", Some(UiAction::Pass));
                    button(b, fonts, "Flee", Some(UiAction::Flee));
                });
                let destination = g.node_name(&g.previous);
                p.spawn(text(
                    fonts,
                    format!("Pass: take the hit. Flee: take the hit, return to {destination}."),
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
                p.spawn(bold(fonts, "Chapter cleared!", 24.0, pal.accent));
                p.spawn(text(fonts, "Choose one card to take with you.", 14.0, TEXT));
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
                p.spawn(bold(fonts, cfg.name.clone(), 22.0, pal.accent));
                p.spawn(text(
                    fonts,
                    format!(
                        "The Jury — resolve {}  patience {}",
                        pips(exam.resolve.max(0), cfg.resolve, '■', '□'),
                        pips(exam.patience.max(0), cfg.patience, '●', '○')
                    ),
                    15.0,
                    TEXT,
                ));
                p.spawn(bold(fonts, format!("“{}”", exam.question), 18.0, TEXT));
                for (i, o) in exam.options.iter().enumerate() {
                    button(
                        p,
                        fonts,
                        &format!("{}. {}", i + 1, o),
                        Some(UiAction::Answer(i)),
                    );
                }
                p.spawn(text(
                    fonts,
                    "Only one of these really happened. Do you remember?",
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
                    cause.title().to_uppercase(),
                    30.0,
                    if won { GOOD } else { BAD },
                ));
                let line = if won {
                    format!("After {} rounds, our student made it.", g.round)
                } else {
                    format!("After {} rounds, our student gave it all up.", g.round)
                };
                p.spawn(text(fonts, line, 16.0, TEXT));
                p.spawn(bold(fonts, ending.clone(), 18.0, TEXT));
                p.spawn(text(fonts, format!("Seed {}", g.seed), 12.0, DIM));
                button(p, fonts, "New game  [N]", Some(UiAction::NewGame));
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
            Node {
                width: Val::Percent(100.),
                height: Val::Percent(100.),
                ..default()
            },
            Pickable::IGNORE,
        ))
        .with_children(|root| overlay(root, &fonts, &state, size, &pal));
}
