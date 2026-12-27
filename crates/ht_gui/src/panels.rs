//! Rebuilding the UI: status chips over the map, and the menu panel with the log.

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
            (&g.position, &g.student, &g.phase, g.travel_mode, opening(&state)),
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
            // Fights, the exam and the ending show their own numbers.
            if !matches!(
                g.phase,
                Phase::Encounter(_) | Phase::FinalExam(_) | Phase::GameOver { .. }
            ) {
                hud(root, &fonts, state, &exploration, &terrain, &assets);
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
    // What the next rent round will really take, after the allowance.
    let interval = cfg.rent_interval.max(1);
    let due = interval - g.round % interval;
    let seasons = &g.data.seasons;
    let then = (g.round + due - 1) / cfg.season_length.max(1);
    let rent = seasons
        .get((then as usize).min(seasons.len().saturating_sub(1)))
        .map_or(s.rent, |season| {
            let (rent, debt) = g.rent_day(season, s.money + cfg.allowance);
            rent + debt
        });
    let short = rent > s.money + cfg.allowance;
    let mut stats = vec![
        Stat {
            icon: "money",
            value: format!("€{}", s.money).into(),
            fill: None,
            alarm: short || s.money <= 0,
            label: text_list([msg("hud-money-label"), crate::radial_menu::housing_details(g)]),
        },
        Stat {
            icon: "grades",
            value: s.grades.to_string().into(),
            fill: part(s.grades, 20),
            alarm: s.grades <= cfg.expel_grades + 2,
            label: msg("hud-grades-label").arg("expel", cfg.expel_grades),
        },
        Stat {
            icon: "social",
            value: s.social.to_string().into(),
            fill: part(s.social, 10),
            alarm: s.depressed || s.social <= 2,
            label: msg("hud-social-label"),
        },
    ];
    // So does health, while something still hurts.
    if s.injury > 0 {
        let sleep = g.data.injuries.as_ref().map_or(0, |i| i.sleep);
        let full = cfg.battle_composure;
        stats.push(Stat {
            icon: "health",
            value: format!("{}/{full}", g.health()).into(),
            fill: part(g.health(), full),
            alarm: s.injury >= g.data.wounds().most,
            label: msg("hud-health-label")
                .arg("health", g.health())
                .arg("full", full)
                .arg("sleep", sleep),
        });
    }
    // Rent speaks up only when it is close or out of reach.
    if rent > 0 && (due <= 2 || short) {
        stats.push(Stat {
            icon: "housing",
            value: msg("hud-rent").arg("rent", rent).arg("rounds", due),
            fill: None,
            alarm: short && due <= 2,
            label: crate::radial_menu::housing_details(g),
        });
    }
    stats
}

fn round_stat(g: &Game) -> Stat {
    let deadline = g.data.config.deadline_rounds;
    let season = content("season", &g.season().id, "name", &g.season().name);
    Stat {
        icon: "round",
        value: format!("{}/{deadline}", g.round).into(),
        fill: Some(g.round as f32 / deadline.max(1) as f32),
        alarm: g.round * 5 >= deadline * 4,
        label: text_list([
            msg("hud-round-label").arg("round", g.round).arg("deadline", deadline),
            content("chapter", &g.map().id, "name", &g.map().name),
            season,
        ]),
    }
}

/// The next thing the chapter asks for, in a few words.
fn next_goal(g: &Game) -> UiText {
    use ht_core::data::Objective;
    let s = &g.student;
    g.map()
        .objective
        .iter()
        .find_map(|objective| match objective {
            Objective::Ects { at_least } if s.ects < *at_least => {
                Some(msg("goal-credits").arg("current", s.ects).arg("target", *at_least))
            }
            Objective::Grades { at_least } if s.grades < *at_least => {
                Some(msg("goal-grades").arg("current", s.grades).arg("target", *at_least))
            }
            Objective::Money { at_least } if s.money < *at_least => {
                Some(msg("goal-money").arg("current", s.money).arg("target", *at_least))
            }
            Objective::Housing { at_least }
                if g.data.housing_index(at_least).is_some_and(|wanted| s.housing < wanted) =>
            {
                Some(msg("goal-home"))
            }
            _ => None,
        })
        .unwrap_or_else(|| msg("goal-go").arg("place", place_name(g, &g.map().exit)))
}

/// Where the ticket leads: the nearest known place that helps, then the exit.
fn goal_place<'a>(g: &'a Game, exploration: &Exploration, terrain: &TerrainCache) -> (&'static str, &'a str) {
    use ht_core::data::Objective;
    let exit = ("goal", g.map().exit.as_str());
    let burnout = g.burnout_warning().is_some();
    if g.objective_met() && !burnout {
        return exit;
    }
    let kinds: &[&'static str] = match g.map().objective.first() {
        _ if burnout => &["friend", "bar"],
        Some(Objective::Housing { .. }) => &["residence", "cheap_residence"],
        Some(Objective::Ects { .. } | Objective::Grades { .. }) => &["university"],
        Some(Objective::Money { .. }) => &["job"],
        None => return exit,
    };
    let distances = g.travel_distances();
    kinds
        .iter()
        .find_map(|kind| {
            g.map()
                .nodes
                .iter()
                .filter(|n| n.kind == *kind && exploration.known(map_point(n, terrain)))
                .min_by_key(|n| distances.get(&n.id).copied().unwrap_or(u32::MAX))
                .map(|n| (*kind, n.id.as_str()))
        })
        .unwrap_or(exit)
}

fn status_chip(row: &mut ChildSpawnerCommands, fonts: &Fonts, assets: &AssetServer, stat: Stat) {
    let color = if stat.alarm { BAD } else { TEXT };
    row.spawn((
        Node {
            height: px(34.),
            align_items: AlignItems::Center,
            column_gap: px(6.),
            padding: UiRect::axes(px(9.), px(2.)),
            border: UiRect::all(px(2.)),
            border_radius: BorderRadius::all(px(17.)),
            ..default()
        },
        MapUiBlocker,
        BackgroundColor(NAVY),
        BorderColor::all(if stat.alarm { BAD } else { INK }),
        crate::map_card_fx::Meter(stat.icon),
        crate::radial_menu::HeaderHint(stat.label),
        bevy::picking::hover::Hovered::default(),
    ))
    .with_children(|tile| {
        tile.spawn((
            ImageNode::new(assets.load(format!("ui/icons/{}.png", stat.icon))),
            Node { width: px(22.), height: px(22.), flex_shrink: 0., ..default() },
            Pickable::IGNORE,
        ));
        tile.spawn((Node { flex_direction: FlexDirection::Column, row_gap: px(1.), ..default() }, Pickable::IGNORE))
            .with_children(|column| {
                column.spawn(bold(fonts, stat.value, 15., color));
                let Some(fill) = stat.fill else { return };
                column
                    .spawn((
                        Node { width: percent(100.), min_width: px(26.), height: px(3.), ..default() },
                        BackgroundColor(Color::srgb(0.24, 0.29, 0.37)),
                        Pickable::IGNORE,
                    ))
                    .with_child((
                        Node { width: percent(fill.clamp(0., 1.) * 100.), height: percent(100.), ..default() },
                        BackgroundColor(if stat.alarm { BAD } else { GOLD }),
                        Pickable::IGNORE,
                    ));
            });
    });
}

/// Loose chips along the top edge; the map stays visible between them.
pub(crate) fn hud(root: &mut ChildSpawnerCommands, fonts: &Fonts, state: &UiState, exploration: &Exploration, terrain: &TerrainCache, assets: &AssetServer) {
    let g = &state.game;
    let (badge, helps) = goal_place(g, exploration, terrain);
    let stage = opening(state);
    if stage == Some(Opening::Station) {
        return;
    }
    let quiet = matches!(stage, Some(Opening::City | Opening::Rooms));
    let group = Node { column_gap: px(8.), align_items: AlignItems::Center, ..default() };
    root.spawn((
        Node {
            position_type: PositionType::Absolute,
            left: px(0.),
            right: px(0.),
            top: px(0.),
            height: px(TOP - 4.),
            align_items: AlignItems::Center,
            justify_content: JustifyContent::SpaceBetween,
            column_gap: px(12.),
            padding: UiRect::horizontal(px(16.)),
            ..default()
        },
        Pickable::IGNORE,
    ))
    .with_children(|bar| {
        bar.spawn((group.clone(), Pickable::IGNORE)).with_children(|row| {
            // Numbers matter once something has a price.
            if !quiet {
                for stat in stats(g) {
                    status_chip(row, fonts, assets, stat);
                }
            }
        });
        // Nobody has asked for anything before the friend writes.
        if stage == Some(Opening::City) {
            bar.spawn(Node::default());
        } else {
        // The goal is a paper ticket: read it, click it to see where.
        bar.spawn((
            Node {
                height: px(38.),
                column_gap: px(8.),
                align_items: AlignItems::Center,
                padding: UiRect::axes(px(12.), px(2.)),
                border: UiRect::all(px(3.)),
                border_radius: BorderRadius::all(px(8.)),
                ..default()
            },
            framed(),
            MapUiBlocker,
            crate::map_card_fx::Meter("credits"),
            crate::radial_menu::HeaderHint(g.burnout_warning().unwrap_or_else(|| g.objective_message())),
            bevy::picking::hover::Hovered::default(),
            UiAction::Locate(helps.to_owned()),
            Hoverable { base: CARD_FACE, hover: PAPER_HOVER },
        ))
        .with_children(|ticket| {
            ticket.spawn((
                ImageNode::new(assets.load(format!("ui/places/{badge}.png"))),
                Node { width: px(26.), height: px(26.), ..default() },
                Pickable::IGNORE,
            ));
            if g.burnout_warning().is_some() {
                ticket.spawn(bold(fonts, msg("goal-burnout").arg("rounds", g.data.config.burnout_rounds.saturating_sub(g.student.depressed_rounds)), 15., BAD_INK));
            } else {
                ticket.spawn(bold(fonts, next_goal(g), 15., if g.objective_met() { GOOD_INK } else { INK }));
            }
        });
        }
        bar.spawn((group, Pickable::IGNORE)).with_children(|row| {
            if !quiet {
                status_chip(row, fonts, assets, round_stat(g));
            }
            button(row, fonts, msg("ui-menu"), Some(UiAction::ToggleMenu));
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
            right: Val::Px(16.0),
            top: Val::Px(TOP + 4.),
            width: Val::Px(344.),
            max_height: Val::Percent(86.),
            flex_direction: FlexDirection::Column,
            padding: UiRect::all(Val::Px(16.0)),
            row_gap: Val::Px(12.0),
            border: UiRect::all(Val::Px(5.)),
            border_radius: BorderRadius::all(Val::Px(15.)),
            overflow: Overflow::clip(),
            ..default()
        },
        GlobalZIndex(40),
        MapUiBlocker,
        framed(),
    ))
    .with_children(|p| {
        p.spawn(Node { column_gap: Val::Px(8.), ..default() }).with_children(|row| {
            run_button(row, fonts, msg("ui-save"), Some(RunAction::Save), false);
            run_button(
                row,
                fonts,
                msg("ui-resume"),
                session.has_save().then_some(RunAction::Resume),
                false,
            );
            button(row, fonts, msg("ui-new-game"), Some(UiAction::NewGame));
        });
        crate::next_steps::objective_checklist(p, fonts, state, exploration, terrain);
        p.spawn(bold(fonts, msg("menu-map"), 15., TAB));
        place_filters(p, fonts, state);
        p.spawn(Node { column_gap: Val::Px(6.), row_gap: Val::Px(6.), flex_wrap: FlexWrap::Wrap, ..default() })
            .with_children(|row| {
                fog_chip(row, fonts, !terrain.open_map);
                if matches!(g.phase, Phase::Bus | Phase::Move { .. }) && g.map().has_transit() {
                    for (label, mode) in [
                        ("ui-walk", ht_core::data::TravelMode::Walk),
                        ("ui-walk-transit", ht_core::data::TravelMode::Transit),
                    ] {
                        chip(row, fonts, msg(label), Some(UiAction::SetTravelMode(mode)), g.travel_mode == mode);
                    }
                }
                if g.nationality.is_some() {
                    chip(row, fonts, msg("ui-intro"), Some(UiAction::ReplayStory), false);
                }
            });
        if matches!(g.phase, Phase::Move { .. }) && !travelling {
            movement_guidance(p, fonts, state, exploration, terrain);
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
                            BAD_INK
                        } else if line.starts_with("──") || line.starts_with("══") {
                            PENCIL
                        } else {
                            INK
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
            skip_opening: false,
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
