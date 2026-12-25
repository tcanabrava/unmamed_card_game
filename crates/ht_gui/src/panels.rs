//! Rebuilding the UI: HUD at the top, turn panel and log on the right.

use crate::prelude::*;

#[derive(Component)]
struct MenuPanel;

#[derive(Resource, Default)]
pub(crate) struct HistoryView {
    pub expanded: bool,
    pub menu_open: bool,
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
    assets: Res<AssetServer>,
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
    let menu_open = history.as_ref().is_some_and(|h| h.menu_open);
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
                (&state.finder.filter, &state.finder.extra_filters),
                state.finder.page
            ),
            (exploration.revision, size, expanded, travelling, menu_open, terrain.open_map)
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
            hud(root, &fonts, state, &pal, &assets);
            if matches!(g.phase, Phase::Encounter(_)) {
                root.spawn(Node { position_type: PositionType::Absolute, left: Val::Px(16.), top: Val::Px(62.), ..default() })
                    .with_child(text(&fonts,msg("battle-quick-tip"),14.,GOLD));
            } else {
                root.spawn(Node { position_type: PositionType::Absolute, right: Val::Px(16.), top: Val::Px(12.), ..default() })
                    .with_children(|button_root| button(button_root, &fonts, msg("ui-menu"), Some(UiAction::ToggleMenu)));
                root.spawn(Node { position_type: PositionType::Absolute, left: Val::Px(16.), top: Val::Px(62.), ..default() })
                    .with_children(|filters| place_filters(filters, &fonts, state));
            }
            if matches!(state.game.phase, Phase::Node) {
                if let Some(index) = state.game.node_options().iter().position(|option| matches!(option.kind, ht_core::game::NodeOptionKind::Leave)) {
                    root.spawn(Node { position_type: PositionType::Absolute, right: Val::Px(16.), top: Val::Px(62.), ..default() })
                        .with_children(|row| chip(row, &fonts, msg("ui-end-turn"), Some(UiAction::NodeOption(index)), false));
                }
            }
            if menu_open && !matches!(state.game.phase, Phase::Encounter(_)) { side_panel(
                root,
                &fonts,
                state,
                &exploration,
                &terrain,
                &session,
                expanded,
                travelling,
            ); }
        });
}

/// One number of the top bar: how full its bar is, and whether it needs care.
struct Stat {
    icon: &'static str,
    value: UiText,
    fill: Option<f32>,
    alarm: bool,
    label: UiText,
}

fn stats(g: &Game) -> Vec<Stat> {
    let s = &g.student;
    let cfg = &g.data.config;
    let part = |value: i32, of: i32| Some(value as f32 / of.max(1) as f32);
    let deadline = cfg.deadline_rounds;
    // What the next rent round will really take, after the allowance.
    let interval = cfg.rent_interval.max(1);
    let due = interval - g.round % interval;
    let seasons = &g.data.seasons;
    let then = (g.round + due - 1) / cfg.season_length.max(1);
    let rent = seasons
        .get((then as usize).min(seasons.len().saturating_sub(1)))
        .map_or(s.rent, |season| (s.rent as f32 * season.rent_multiplier).round() as i32);
    let short = rent > s.money + cfg.allowance;
    let mut stats = vec![
        Stat {
            icon: "round",
            value: format!("{}/{deadline}", g.round).into(),
            fill: part(g.round as i32, deadline as i32),
            alarm: g.round * 5 >= deadline * 4,
            label: msg("hud-round-label"),
        },
        Stat {
            icon: "money",
            value: format!("€{}", s.money).into(),
            fill: None,
            alarm: short || s.money <= 0,
            label: msg("hud-money-label"),
        },
        Stat {
            icon: "grades",
            value: format!("{}/20", s.grades).into(),
            fill: part(s.grades, 20),
            alarm: s.grades <= cfg.expel_grades + 2,
            label: msg("hud-grades-label"),
        },
        Stat {
            icon: "social",
            value: format!("{}/10", s.social).into(),
            fill: part(s.social, 10),
            alarm: s.depressed || s.social <= 2,
            label: msg("hud-social-label"),
        },
        Stat {
            icon: "credits",
            value: s.ects.to_string().into(),
            fill: None,
            alarm: false,
            label: msg("hud-credits-label"),
        },
    ];
    stats.push(Stat {
        icon: "housing",
        value: if rent > 0 {
            msg("hud-rent").arg("rent", rent).arg("rounds", due)
        } else {
            UiText::default()
        },
        fill: None,
        alarm: short && due <= 2,
        label: crate::radial_menu::housing_details(g),
    });
    stats
}

pub(crate) fn hud(root: &mut ChildSpawnerCommands, fonts: &Fonts, state: &UiState, pal: &Palette, assets: &AssetServer) {
    let g = &state.game;
    root.spawn((
        Node {
            position_type: PositionType::Absolute,
            left: Val::Px(0.0),
            right: Val::Px(0.0),
            top: Val::Px(0.0),
            height: Val::Px(TOP),
            flex_direction: FlexDirection::Column,
            justify_content: JustifyContent::FlexStart,
            padding: UiRect { left: Val::Px(16.), right: Val::Px(16.), top: Val::Px(5.), ..default() },
            border: UiRect::bottom(Val::Px(2.)),
            row_gap: Val::Px(3.0),
            ..default()
        },
        BackgroundColor(NAVY),
        BorderColor::all(FRAME),
    ))
    .with_children(|h| {
        h.spawn(Node { column_gap: Val::Px(8.), align_items: AlignItems::Center, ..default() })
            .with_children(|row| {
                for stat in stats(g) {
                    let color = if stat.alarm { BAD } else { pal.accent };
                    row.spawn((
                        Node {
                            height: Val::Px(33.),
                            align_items: AlignItems::Center,
                            column_gap: Val::Px(6.),
                            padding: UiRect::axes(Val::Px(8.), Val::Px(2.)),
                            border: UiRect::all(Val::Px(1.)),
                            border_radius: BorderRadius::all(Val::Px(6.)),
                            ..default()
                        },
                        BackgroundColor(PANEL),
                        BorderColor::all(if stat.alarm { BAD } else { Color::srgb(0.17, 0.23, 0.31) }),
                        crate::map_card_fx::Meter(stat.icon),
                        crate::radial_menu::HeaderHint(stat.label),
                        bevy::picking::hover::Hovered::default(),
                    ))
                    .with_children(|tile| {
                        tile.spawn((ImageNode::new(assets.load(format!("ui/icons/{}.png", stat.icon))),
                            Node { width: Val::Px(24.), height: Val::Px(24.), flex_shrink: 0., ..default() }, Pickable::IGNORE));
                        if stat.value == UiText::default() { return; }
                        tile.spawn((Node { flex_direction: FlexDirection::Column, row_gap: Val::Px(1.), ..default() }, Pickable::IGNORE))
                            .with_children(|column| {
                                column.spawn(bold(fonts, stat.value, 16., color));
                                let Some(fill) = stat.fill else { return };
                                column.spawn((
                                    Node { width: Val::Percent(100.), height: Val::Px(4.), ..default() },
                                    BackgroundColor(Color::srgb(0.2, 0.22, 0.28)),
                                    Pickable::IGNORE,
                                ))
                                .with_child((
                                    Node { width: Val::Percent(fill.clamp(0., 1.) * 100.), height: Val::Percent(100.), ..default() },
                                    BackgroundColor(color),
                                    Pickable::IGNORE,
                                ));
                            });
                    });
                }
                row.spawn(text(fonts, content("season", &g.season().id, "name", &g.season().name), 13., TEXT));
                if g.is_night() { row.spawn(bold(fonts, msg("hud-night"), 13., Color::srgb(0.6, 0.72, 1.))); }
            });
        h.spawn(Node { column_gap: Val::Px(12.), ..default() }).with_children(|row| {
            row.spawn(text(fonts, content("chapter", &g.map().id, "name", &g.map().name), 13., TEXT));
            if let Some(warning) = g.burnout_warning() {
                row.spawn(bold(fonts, warning, 13., BAD));
            } else if g.objective_met() {
                row.spawn(bold(fonts, msg("hud-goal-met-go"), 13., GOOD));
            } else {
                row.spawn(bold(fonts, msg("hud-goal").arg("objective", g.objective_message()), 13., GOLD));
            }
        });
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
    root.spawn((MenuPanel,
        Node {
            position_type: PositionType::Absolute,
            right: Val::Px(0.0),
            top: Val::Px(TOP),
            width: Val::Px(380.),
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
        button(p, fonts, msg("ui-new-game"), Some(UiAction::NewGame));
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
        fog_chip(p, fonts, !terrain.open_map);
        turn_compass(p, fonts, g);
        crate::next_steps::objective_checklist(p, fonts, state, exploration, terrain);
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
                if let Some(index) = g.node_options().iter().position(|option| matches!(option.kind, ht_core::game::NodeOptionKind::Leave)) {
                    button(p, fonts, msg("ui-end-turn"), Some(UiAction::NodeOption(index)));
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
                                in_sight(exploration, terrain, map_point(node, terrain))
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
        app.add_plugins((MinimalPlugins, bevy::asset::AssetPlugin::default()))
            .init_asset::<Image>()
            .insert_resource(state)
            .insert_resource(Fonts {
                regular: default(),
                bold: default(),
            })
            .init_resource::<Exploration>()
            .init_resource::<TerrainCache>()
            .init_resource::<SaveSession>()
            .init_resource::<HistoryView>()
            .add_systems(Update, rebuild_ui);
        app.world_mut().spawn(Window::default());
        app.update();
        assert_eq!(app.world_mut().query_filtered::<Entity, With<MenuPanel>>().iter(app.world()).count(), 0);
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
        app.world_mut().resource_mut::<HistoryView>().menu_open = true;
        app.world_mut().resource_mut::<UiState>().dirty = true;
        app.update();
        assert_eq!(app.world_mut().query_filtered::<Entity, With<MenuPanel>>().iter(app.world()).count(), 1);
        app.world_mut().resource_mut::<HistoryView>().menu_open = false;
        app.world_mut().resource_mut::<UiState>().dirty = true;
        app.update();
        assert_eq!(app.world_mut().query_filtered::<Entity, With<MenuPanel>>().iter(app.world()).count(), 0);

    }
}

#[cfg(test)]
mod hud_tests {
    use super::*;

    #[test]
    fn low_numbers_raise_the_alarm_and_the_rent_says_when_it_is_due() {
        let data = Arc::new(
            GameData::load(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/data")).unwrap(),
        );
        let mut game = Game::new(data, 1867);
        let alarms = |game: &Game| -> Vec<_> {
            stats(game).iter().filter(|s| s.alarm).map(|s| s.icon).collect()
        };
        assert!(alarms(&game).is_empty(), "a new run starts calm");
        game.student.social = 1;
        game.student.grades = game.data.config.expel_grades + 1;
        game.student.rent = game.data.config.allowance + 300;
        game.student.money = 100;
        game.round = game.data.config.rent_interval - 1;
        assert_eq!(alarms(&game), ["money", "grades", "social", "housing"]);
        let rent = stats(&game).pop().unwrap().value.english();
        let charged = game.student.rent as f32 * game.season().rent_multiplier;
        assert!(rent.contains(&format!("€{charged:.0}")), "{rent}");
        assert!(rent.contains("1 round"), "{rent}");
        // The allowance arrives before the rent is taken.
        game.student.rent = game.data.config.allowance.max(1);
        assert!(!alarms(&game).contains(&"money"));
    }
}
