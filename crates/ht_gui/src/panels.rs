//! Rebuilding the UI: HUD at the top, turn panel and log on the right.

use crate::prelude::*;

pub(crate) fn rebuild_ui(
    mut commands: Commands,
    mut state: ResMut<UiState>,
    exploration: Res<Exploration>,
    terrain: Res<TerrainCache>,
    session: Res<SaveSession>,
    motion: Res<CardPoses>,
    fonts: Option<Res<Fonts>>,
    window: Single<&Window>,
    roots: Query<Entity, With<UiRoot>>,
) {
    let Some(fonts) = fonts else { return };
    let size = Vec2::new(window.width(), window.height());
    if !state.dirty && size == state.last_size {
        return;
    }
    state.dirty = false;
    state.last_size = size;
    departing_cards(&mut commands, &fonts, &state, &motion);
    for r in &roots {
        commands.entity(r).despawn();
    }
    let pal = palette(&state.game.season().id);
    let state = &*state;

    commands
        .spawn((
            UiRoot,
            Node {
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                ..default()
            },
            Pickable::IGNORE,
        ))
        .with_children(|root| {
            hud(root, &fonts, state, &pal);
            side_panel(root, &fonts, state, size, &exploration, &terrain, &session);
            overlay(root, &fonts, state, size, &pal);
            hand_fan(root, &fonts, state, size, &motion);
        });
}

pub(crate) fn hud(root: &mut ChildSpawnerCommands, fonts: &Fonts, state: &UiState, pal: &Palette) {
    let g = &state.game;
    let met = if g.objective_met() {
        "  ✓ goal met"
    } else {
        ""
    };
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
        h.spawn(bold(fonts, g.status(), 18.0, pal.accent));
        if let Some(nav)=&g.map().navigation {h.spawn(text(fonts,format!("{} · {} buildings · 1 point / {} m · €{} support / {} rounds",nav.difficulty,g.map().nodes.len(),nav.metres_per_point,state.data.config.allowance,state.data.config.rent_interval),12.,DIM));}
        h.spawn(text(
            fonts,
            format!(
                "{} — Goal: {}{met}      (drag or WASD to move the map · wheel to zoom · C to centre)",
                g.map().name,
                g.objective_text()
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
    size: Vec2,
    exploration: &Exploration,
    terrain: &TerrainCache,
    session: &SaveSession,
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
        button(
            p,
            fonts,
            "New game / difficulty [N]",
            Some(UiAction::NewGame),
        );
        p.spawn(Node {
            column_gap: Val::Px(6.),
            ..default()
        })
        .with_children(|row| {
            run_button(row, fonts, "Save [F5]", Some(RunAction::Save), false);
            run_button(
                row,
                fonts,
                "Resume [F9]",
                session.has_save().then_some(RunAction::Resume),
                false,
            );
        });
        if let Some(n) = g.nationality {
            p.spawn(text(
                fonts,
                format!("{} · fictional nationality", n.profile().nationality),
                12.,
                Color::srgb(0.1, 0.9, 0.92),
            ));
            button(
                p,
                fonts,
                "Read the introduction",
                Some(UiAction::ReplayStory),
            );
        }
        if matches!(g.phase, Phase::Bus | Phase::Move { .. }) {
            p.spawn(Node {
                column_gap: Val::Px(6.),
                ..default()
            })
            .with_children(|row| {
                chip(
                    row,
                    fonts,
                    "Walk",
                    Some(UiAction::SetTravelMode(ht_core::data::TravelMode::Walk)),
                    g.travel_mode == ht_core::data::TravelMode::Walk,
                );
                if g.map().has_transit() {
                    chip(
                        row,
                        fonts,
                        "Walk + transit",
                        Some(UiAction::SetTravelMode(ht_core::data::TravelMode::Transit)),
                        g.travel_mode == ht_core::data::TravelMode::Transit,
                    );
                }
            });
        }
        match &g.phase {
            Phase::Bus => {
                p.spawn(bold(fonts, "Your turn", 18.0, TEXT));
                p.spawn(text(
                    fonts,
                    format!("You are at {}.", g.node_name(&g.position)),
                    14.0,
                    TEXT,
                ));
                if g.student.bus_bonus != 0 {
                    p.spawn(text(
                        fonts,
                        format!("Next movement roll {:+}", g.student.bus_bonus),
                        14.0,
                        DIM,
                    ));
                }
                button(p, fonts, "Roll movement  [Space]", Some(UiAction::RollBus));
                p.spawn(text(
                    fonts,
                    "Help (♥) and bus cards can be played before rolling.",
                    12.0,
                    DIM,
                ));
            }
            Phase::Move { steps } => {
                p.spawn(bold(
                    fonts,
                    format!("Travel up to {steps} {}", g.map().movement_unit(*steps)),
                    18.0,
                    TEXT,
                ));
                p.spawn(text(
                    fonts,
                    "Select a highlighted stop to preview its route, then confirm Travel here.",
                    14.0,
                    DIM,
                ));
                movement_guidance(p, fonts, state, exploration, terrain);
                button(
                    p,
                    fonts,
                    "Stay here",
                    Some(UiAction::Travel(g.position.clone())),
                );
            }
            Phase::Node => {
                p.spawn(bold(fonts, g.node_name(&g.position), 18.0, TEXT));
                for (i, o) in g.node_options().iter().enumerate() {
                    let label = format!("{}. {}", i + 1, o.label);
                    button(
                        p,
                        fonts,
                        &label,
                        o.available.then_some(UiAction::NodeOption(i)),
                    );
                }
            }
            _ => {
                p.spawn(text(fonts, "See the panel on the map.", 14.0, DIM));
            }
        }
        p.spawn(text(
            fonts,
            format!(
                "Deck {} · Discard {} · The System holds {} card(s)",
                g.deck.draw.len(),
                g.deck.discard.len(),
                g.system_hand.len()
            ),
            12.0,
            DIM,
        ));

        // Log: newest at the bottom, as many lines as roughly fit.
        p.spawn(bold(fonts, "What happened", 14.0, DIM));
        let lines = (((size.y - TOP) * 0.62) / 17.0).max(4.0) as usize;
        let start = state.log.len().saturating_sub(lines);
        p.spawn(Node {
            flex_direction: FlexDirection::Column,
            row_gap: Val::Px(1.0),
            ..default()
        })
        .with_children(|l| {
            for line in state.log.iter().skip(start) {
                let color = if line.starts_with('✗') {
                    BAD
                } else if line.starts_with("──") || line.starts_with("══") {
                    DIM
                } else {
                    TEXT
                };
                l.spawn(text(
                    fonts,
                    fog_log_line(line, g.map(), |node| {
                        exploration.visible(map_point(node, terrain))
                    }),
                    12.0,
                    color,
                ));
            }
        });
    });
}
