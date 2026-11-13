//! Rebuilding the UI: HUD at the top, turn panel and log on the right.

use crate::prelude::*;

#[derive(Resource, Default)]
pub(crate) struct HistoryView {
    pub expanded: bool,
}

pub(crate) fn rebuild_ui(
    mut commands: Commands,
    mut state: ResMut<UiState>,
    exploration: Res<Exploration>,
    terrain: Res<TerrainCache>,
    session: Res<SaveSession>,
    history: Option<Res<HistoryView>>,
    motion: Option<Res<TravelMotion>>,
    fonts: Option<Res<Fonts>>,
    window: Single<&Window>,
    roots: Query<Entity, With<UiRoot>>,
    mut previous: Local<String>,
) {
    let Some(fonts) = fonts else { return };
    let size = Vec2::new(window.width(), window.height());
    if !state.dirty && size == state.last_size {
        return;
    }
    state.dirty = false;
    state.last_size = size;
    let expanded = history.as_ref().is_some_and(|h| h.expanded);
    let travelling = motion.is_some_and(|m| m.busy());
    let g = &state.game;
    let key = format!(
        "{:?}",
        (
            (
                Arc::as_ptr(&state.data) as usize,
                g.seed,
                g.map_index,
                g.round,
                g.nationality
            ),
            (&g.position, &g.student, &g.phase, g.travel_mode),
            (
                &g.police,
                g.police_cooldown,
                &g.node_enemies,
                &g.laws,
                g.system_hand.len()
            ),
            (
                &state.log,
                &state.inspected,
                state.finder.filter,
                state.finder.page
            ),
            (exploration.revision, size, expanded, travelling)
        )
    );
    if *previous == key {
        return;
    }
    *previous = key;
    for r in &roots {
        commands.entity(r).despawn();
    }
    let pal = palette(&state.game.season().id);
    let state = &*state;

    commands
        .spawn((
            UiRoot,
            GlobalZIndex(8),
            Node {
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                ..default()
            },
            Pickable::IGNORE,
        ))
        .with_children(|root| {
            hud(root, &fonts, state, &pal);
            side_panel(
                root,
                &fonts,
                state,
                &exploration,
                &terrain,
                &session,
                expanded,
                travelling,
            );
        });
}

pub(crate) fn hud(root: &mut ChildSpawnerCommands, fonts: &Fonts, state: &UiState, pal: &Palette) {
    let g = &state.game;
    root.spawn((
        Node {
            position_type: PositionType::Absolute,
            left: Val::Px(0.0),
            right: Val::Px(0.0),
            top: Val::Px(0.0),
            height: Val::Px(TOP),
            flex_direction: FlexDirection::Column,
            justify_content: JustifyContent::Center,
            padding: UiRect::horizontal(Val::Px(16.0)),
            row_gap: Val::Px(4.0),
            ..default()
        },
        BackgroundColor(PANEL),
    ))
    .with_children(|h| {
        let s = &g.student;
        h.spawn(bold(
            fonts,
            msg("hud-stats")
                .arg("round", g.round)
                .arg("deadline", state.data.config.deadline_rounds)
                .arg(
                    "season",
                    content("season", &g.season().id, "name", &g.season().name),
                )
                .arg("money", s.money)
                .arg("grades", s.grades)
                .arg("social", s.social)
                .arg("ects", s.ects)
                .arg(
                    "housing",
                    content("housing", &g.housing().id, "name", &g.housing().name),
                )
                .arg(
                    "condition",
                    if s.depressed {
                        msg("hud-depressed")
                    } else {
                        UiText::Raw(String::new())
                    },
                ),
            18.,
            pal.accent,
        ));
        h.spawn(text(
            fonts,
            msg("hud-objective")
                .arg(
                    "chapter",
                    content("chapter", &g.map().id, "name", &g.map().name),
                )
                .arg("objective", objective_text(g))
                .arg(
                    "complete",
                    if g.objective_met() {
                        msg("hud-goal-met")
                    } else {
                        UiText::Raw(String::new())
                    },
                ),
            13.0,
            TEXT,
        ));
    });
}

pub(crate) fn side_panel(
    root: &mut ChildSpawnerCommands,
    fonts: &Fonts,
    state: &UiState,
    exploration: &Exploration,
    terrain: &TerrainCache,
    session: &SaveSession,
    expanded: bool,
    travelling: bool,
) {
    let g = &state.game;
    root.spawn((
        Node {
            position_type: PositionType::Absolute,
            right: Val::Px(0.0),
            top: Val::Px(TOP),
            width: Val::Px(RIGHT),
            bottom: Val::Px(0.0),
            flex_direction: FlexDirection::Column,
            padding: UiRect::all(Val::Px(12.0)),
            row_gap: Val::Px(8.0),
            overflow: Overflow::clip(),
            ..default()
        },
        BackgroundColor(PANEL),
    ))
    .with_children(|p| {
        button(p, fonts, msg("ui-menu"), Some(UiAction::NewGame));
        p.spawn(Node {
            column_gap: Val::Px(6.),
            ..default()
        })
        .with_children(|row| {
            run_button(row, fonts, msg("ui-save"), Some(RunAction::Save), false);
            run_button(
                row,
                fonts,
                msg("ui-resume"),
                session.has_save().then_some(RunAction::Resume),
                false,
            );
        });
        if let Some(n) = g.nationality {
            p.spawn(Node {
                column_gap: Val::Px(8.),
                align_items: AlignItems::Center,
                ..default()
            })
            .with_children(|row| {
                row.spawn(text(
                    fonts,
                    country_text(n, "nationality"),
                    12.,
                    Color::srgb(0.1, 0.9, 0.92),
                ));
                chip(
                    row,
                    fonts,
                    msg("ui-intro"),
                    Some(UiAction::ReplayStory),
                    false,
                );
            });
        }
        turn_compass(p, fonts, g);
        if matches!(g.phase, Phase::Bus | Phase::Move { .. }) {
            p.spawn(Node {
                column_gap: Val::Px(6.),
                ..default()
            })
            .with_children(|row| {
                chip(
                    row,
                    fonts,
                    msg("ui-walk"),
                    Some(UiAction::SetTravelMode(ht_core::data::TravelMode::Walk)),
                    g.travel_mode == ht_core::data::TravelMode::Walk,
                );
                if g.map().has_transit() {
                    chip(
                        row,
                        fonts,
                        msg("ui-walk-transit"),
                        Some(UiAction::SetTravelMode(ht_core::data::TravelMode::Transit)),
                        g.travel_mode == ht_core::data::TravelMode::Transit,
                    );
                }
            });
        }
        if travelling {
            p.spawn(bold(fonts, msg("movement-travelling"), 18., PLAYER_COLOR));
            return;
        }
        match &g.phase {
            Phase::Bus => {
                if g.student.bus_bonus != 0 {
                    p.spawn(text(
                        fonts,
                        msg("movement-next-roll").arg("bonus", signed(g.student.bus_bonus)),
                        14.0,
                        DIM,
                    ));
                }
                button(
                    p,
                    fonts,
                    msg("ui-roll-movement-space"),
                    Some(UiAction::RollBus),
                );
            }
            Phase::Move { steps } => {
                p.spawn(bold(
                    fonts,
                    msg("movement-budget").arg("count", *steps),
                    18.0,
                    TEXT,
                ));

                movement_guidance(p, fonts, state, exploration, terrain);
                button(
                    p,
                    fonts,
                    msg("ui-stay-here"),
                    Some(UiAction::Travel(g.position.clone())),
                );
            }
            Phase::Node => {
                p.spawn(bold(fonts, msg("ui-what-will-you-do"), 18.0, TEXT));
                for (i, o) in g.node_options().iter().enumerate() {
                    let label = msg("numbered-choice")
                        .arg("number", i + 1)
                        .arg("choice", node_option_text(g, o));
                    button(
                        p,
                        fonts,
                        &label,
                        o.available.then_some(UiAction::NodeOption(i)),
                    );
                }
            }
            _ => {
                let cue = turn_cue(&g.phase);
                if cue.stage.is_some() {
                    p.spawn(bold(fonts, cue.title, 18., TEXT));
                }
            }
        }
        run_button(
            p,
            fonts,
            if expanded {
                msg("ui-history")
            } else {
                msg("ui-history-alternate")
            },
            Some(RunAction::History),
            expanded,
        );
        p.spawn((
            ScrollablePanel,
            ScrollPosition::default(),
            Node {
                flex_grow: 1.,
                flex_basis: Val::Px(0.),
                min_height: Val::Px(48.),
                overflow: Overflow::scroll_y(),
                ..default()
            },
        ))
        .with_children(|scroll| {
            scroll
                .spawn(Node {
                    width: Val::Percent(100.),
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(3.),
                    flex_shrink: 0.,
                    ..default()
                })
                .with_children(|l| {
                    for line in state
                        .log
                        .iter()
                        .rev()
                        .take(if expanded { LOG_KEEP } else { 1 })
                    {
                        let color = if line.starts_with("✗") {
                            BAD
                        } else if line.starts_with("──") || line.starts_with("══") {
                            DIM
                        } else {
                            TEXT
                        };
                        l.spawn(text(
                            fonts,
                            fog_message(line, g.map(), |node| {
                                exploration.visible(map_point(node, terrain))
                            }),
                            12.0,
                            color,
                        ));
                    }
                });
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reading_a_hand_card_keeps_the_hud_and_scrollable_history_entities() {
        let data = Arc::new(
            GameData::load(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/data")).unwrap(),
        );
        let game = Game::new(data.clone(), 1867);
        let mut state = UiState {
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
        state.pull_log();
        let mut app = App::new();
        app.insert_resource(state)
            .insert_resource(Fonts {
                regular: default(),
                bold: default(),
            })
            .init_resource::<Exploration>()
            .init_resource::<TerrainCache>()
            .init_resource::<SaveSession>()
            .add_systems(Update, rebuild_ui);
        app.world_mut().spawn(Window::default());
        app.update();
        let root = app
            .world_mut()
            .query_filtered::<Entity, With<UiRoot>>()
            .iter(app.world())
            .next()
            .unwrap();
        app.world_mut()
            .resource_mut::<UiState>()
            .dispatch(UiAction::Hand(0));
        app.update();
        assert!(
            app.world().get_entity(root).is_ok(),
            "Reading a hand card recreated the HUD/history"
        );
        app.world_mut()
            .resource_mut::<UiState>()
            .dispatch(UiAction::RollBus);
        app.update();
        assert!(
            app.world().get_entity(root).is_err(),
            "A new turn phase did not refresh the HUD"
        );
    }
}
