//! The city graph in world space: nodes, labels, tags, edges, tooltip.

use crate::prelude::*;

pub(crate) fn node_tags(state: &UiState, pal: &Palette, id: &str) -> Vec<(String, Color)> {
    let g = &state.game;
    let mut tags = Vec::new();
    if g.student.home.as_deref() == Some(id) {
        tags.push(("⌂ home".to_string(), GOOD));
    }
    if g.map().exit == id {
        tags.push(("⚑ exit".into(), pal.accent));
    }
    if g.police == id {
        tags.push(("POLICE".into(), Color::srgb(0.45, 0.65, 1.0)));
    }
    if g.politician == id {
        tags.push(("politician".into(), Color::srgb(0.95, 0.75, 0.40)));
    }
    if let Some(e) = g.node_enemies.get(id) {
        tags.push((state.data.enemies[e].name.clone(), BAD));
    }
    if let Some(l) = g.laws.get(id) {
        tags.push((
            format!("law: {}", state.data.laws[&l.law].name),
            Color::srgb(0.9, 0.9, 0.55),
        ));
    }
    tags
}

/// A screen-readable label anchored to a point on the 3D navigation plane.
#[derive(Component)]
pub(crate) struct MapLabel {
    at: Vec3,
    offset: f32,
    street: bool,
    important: bool,
}

pub(crate) fn map_label(
    parent: &mut ChildSpawnerCommands,
    font: &Handle<Font>,
    s: &str,
    size: f32,
    color: Color,
    at: Vec2,
    offset: f32,
    street: bool,
    navigation_height: f32,
) {
    parent.spawn((
        MapLabel {
            at: at.extend(navigation_height + 2.0),
            offset,
            street,
            important: s.starts_with("●")
                || s.starts_with("▲")
                || s.starts_with("◆")
                || s.starts_with("⚑")
                || s.starts_with("SELECTED"),
        },
        Node {
            position_type: PositionType::Absolute,
            padding: UiRect::axes(Val::Px(5.0), Val::Px(2.0)),
            ..default()
        },
        BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.62)),
        Pickable::IGNORE,
        children![(
            Text::new(s),
            TextFont::from_font_size(size).with_font(font.clone()),
            TextColor(color),
            Pickable::IGNORE
        )],
    ));
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn rebuild_map(
    mut commands: Commands,
    mut state: ResMut<UiState>,
    terrain: Res<TerrainCache>,
    exploration: Res<Exploration>,
    fonts: Option<Res<Fonts>>,
    assets: Option<Res<MapAssets>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    roots: Query<Entity, With<MapRoot>>,
    mut clear: ResMut<ClearColor>,
) {
    let (Some(fonts), Some(assets)) = (fonts, assets) else {
        return;
    };
    if !state.map_dirty {
        return;
    }
    state.map_dirty = false;
    for r in &roots {
        commands.entity(r).despawn();
    }
    let navigation_height = terrain.navigation_height.max(MAP_HEIGHT);
    let pal = palette(&state.game.season().id);
    clear.0 = pal.background;
    let state = &*state;
    let g = &state.game;
    let map = g.map();
    let reachable: BTreeSet<String> = g.destinations().into_iter().map(|(n, _)| n).collect();
    let moving = matches!(g.phase, Phase::Move { .. });

    commands
        .spawn((
            MapRoot,
            Transform::default(),
            Visibility::default(),
            Node {
                position_type: PositionType::Absolute,
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                ..default()
            },
            GlobalZIndex(-1),
            Pickable::IGNORE,
        ))
        .with_children(|root| {
            for n in &map.nodes {
                let known = exploration.known(map_point(n, &terrain));
                let visible = exploration.visible(map_point(n, &terrain));
                let selected = state.inspected.as_deref() == Some(&n.id);
                let reachable_stop = reachable.contains(&n.id);
                if !known && !reachable_stop && n.id != map.exit {
                    continue;
                }

                let p = map_point(n, &terrain);
                let street = n.kind == "street";
                let hostile = visible && g.node_enemies.contains_key(&n.id);
                let police = visible && g.police == n.id;
                let here = g.position == n.id;
                let can_go = moving && reachable.contains(&n.id);
                let r = if here {
                    15.
                } else if hostile || police {
                    14.
                } else if street {
                    5.
                } else {
                    10.
                };
                let mut fill = if here {
                    PLAYER_COLOR
                } else if hostile {
                    BAD
                } else if police {
                    Color::srgb(0.4, 0.65, 1.)
                } else if !known {
                    Color::srgb(0.6, 0.65, 0.7)
                } else {
                    node_color(&n.kind)
                };
                if moving && !can_go && !hostile && !police && !here {
                    fill = fill.with_alpha(0.35);
                }
                let ring = if selected {
                    Some((GOLD, 5.))
                } else if here {
                    Some((PLAYER_COLOR, 8.0))
                } else if can_go {
                    Some((pal.accent, 5.0))
                } else if !street {
                    Some((Color::srgba(0.0, 0.0, 0.0, 0.7), 2.5))
                } else {
                    None
                };
                if let Some((c, w)) = ring {
                    root.spawn((
                        Mesh3d(assets.circle.clone()),
                        MeshMaterial3d(materials.add(StandardMaterial {
                            base_color: c,
                            unlit: true,
                            ..default()
                        })),
                        Transform::from_translation(p.extend(navigation_height))
                            .with_scale(Vec3::splat(r + w)),
                        Pickable::IGNORE,
                    ));
                }
                root.spawn((
                    Mesh3d(if here {
                        assets.circle.clone()
                    } else if hostile {
                        assets.triangle.clone()
                    } else if police {
                        assets.diamond.clone()
                    } else {
                        assets.circle.clone()
                    }),
                    MeshMaterial3d(materials.add(StandardMaterial {
                        base_color: fill,
                        unlit: true,
                        alpha_mode: AlphaMode::Blend,
                        ..default()
                    })),
                    Transform::from_translation(p.extend(navigation_height + 0.1))
                        .with_scale(Vec3::splat(r)),
                    Pickable::IGNORE,
                ));
                if here {
                    root.spawn((
                        PlayerPulse,
                        Mesh3d(assets.circle.clone()),
                        MeshMaterial3d(materials.add(StandardMaterial {
                            base_color: PLAYER_COLOR.with_alpha(0.4),
                            alpha_mode: AlphaMode::Blend,
                            unlit: true,
                            ..default()
                        })),
                        Transform::from_translation(p.extend(navigation_height + 0.2))
                            .with_scale(Vec3::splat(24.)),
                        Pickable::IGNORE,
                    ));
                }

                let mut y = r + 6.;
                let stops = g
                    .destinations()
                    .iter()
                    .find(|(id, _)| id == &n.id)
                    .map(|(_, d)| *d);
                let mut label = if here {
                    format!("● YOU · {}", n.name)
                } else if !known && n.id == map.exit {
                    "⚑ Goal · unexplored".into()
                } else if !known {
                    if selected {
                        "SELECTED · [?] Explore".into()
                    } else {
                        "[?] Explore".into()
                    }
                } else {
                    format!(
                        "{} {}{}",
                        place_badge(&n.kind),
                        n.name,
                        stops.map(|d| format!(" · {d} stops")).unwrap_or_default()
                    )
                };
                if selected && !here && !label.starts_with("SELECTED") {
                    label = format!("SELECTED · {label}");
                }
                if !street || here || selected || can_go {
                    map_label(
                        root,
                        &fonts.bold,
                        &label,
                        if here { 16. } else { 12. },
                        if here {
                            PLAYER_COLOR
                        } else if can_go {
                            GOLD
                        } else {
                            TEXT
                        },
                        p,
                        y,
                        street && !here && !selected,
                        navigation_height,
                    );
                    y += 22.;
                }
                if known {
                    for (tag, color) in node_tags(state, &pal, &n.id) {
                        // Moving threats disappear outside current vision, even in explored areas.
                        if !visible && tag != "⌂ home" && !tag.contains("exit") {
                            continue;
                        }
                        let tag = if tag == "politician" {
                            "◆ OFFICIAL".into()
                        } else if tag == "POLICE" {
                            "◆ POLICE".into()
                        } else if g
                            .node_enemies
                            .get(&n.id)
                            .is_some_and(|id| state.data.enemies[id].name == tag)
                        {
                            format!("▲ {tag}")
                        } else {
                            tag
                        };
                        map_label(
                            root,
                            &fonts.bold,
                            &tag,
                            13.,
                            color,
                            p,
                            y,
                            false,
                            navigation_height,
                        );
                        y += 21.;
                    }
                }
            }
        });
}

pub(crate) fn project_map_labels(
    cam: Res<CameraControl>,
    camera: Single<(&Camera, &GlobalTransform), With<Camera3d>>,
    mut labels: Query<(&MapLabel, &mut Node, &mut Visibility)>,
) {
    let (camera, transform) = *camera;
    for (label, mut node, mut visibility) in &mut labels {
        let point = camera.world_to_viewport(transform, label.at);
        if let Ok(point) = point
            && (label.important
                || if label.street {
                    cam.zoom < STREET_LABEL_ZOOM
                } else {
                    cam.zoom < 1.7
                })
        {
            node.left = Val::Px(point.x + 12.0);
            node.top = Val::Px(point.y + label.offset);
            *visibility = Visibility::Inherited;
        } else {
            *visibility = Visibility::Hidden;
        }
    }
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub(crate) fn update_tooltip(
    state: Res<UiState>,
    terrain: Res<TerrainCache>,
    exploration: Res<Exploration>,
    cam: Res<CameraControl>,
    hover: Res<HoverMap>,
    ui_nodes: Query<(), With<Node>>,
    window: Single<&Window>,
    camera: Single<(&Camera, &GlobalTransform)>,
    mut tip: Single<(&mut Node, &mut Visibility, &Children), With<Tooltip>>,
    mut texts: Query<&mut Text>,
) {
    let (camera, tf) = *camera;
    let found = if pointer_over_ui(&hover, &ui_nodes) {
        None
    } else {
        cursor_world(
            &window,
            camera,
            tf,
            terrain.navigation_height.max(MAP_HEIGHT),
        )
        .and_then(|p| node_at(&state, &exploration, &terrain, p, cam.zoom))
    };
    let (node, vis, children) = &mut *tip;
    let game_line = found.and_then(|id| {
        let g = &state.game;
        let n = g.map().node(&id)?;
        if !exploration.known(map_point(n, &terrain)) {
            return Some("[?] Unexplored stop — select to preview travel".into());
        }
        let kind = state
            .data
            .node_types
            .get(&n.kind)
            .map(|t| t.name.as_str())
            .unwrap_or(&n.kind);
        let mut line = format!("{} — {}", n.name, kind);
        if let Some((_, d)) = g.destinations().into_iter().find(|(x, _)| *x == id) {
            line += &format!(" · {d} stop{}", if d == 1 { "" } else { "s" });
        }
        Some(line)
    });
    let line = game_line.or_else(|| {
        if pointer_over_ui(&hover, &ui_nodes) || cam.zoom >= STREET_LABEL_ZOOM {
            return None;
        }
        let cursor = window.cursor_position()?;
        terrain
            .places
            .iter()
            .filter(|place| exploration.known(Vec2::new(place.position[0], place.position[1])))
            .filter_map(|place| {
                let point = camera
                    .world_to_viewport(tf, Vec3::from(place.position))
                    .ok()?;
                let distance = point.distance_squared(cursor);
                (distance < 144.).then_some((distance, place))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, place)| format!("{} — {} · scenery", place.name, place.kind))
    });
    let Some(line) = line else {
        **vis = Visibility::Hidden;
        return;
    };
    if let Some(c) = window.cursor_position() {
        node.left = Val::Px(c.x + 16.0);
        node.top = Val::Px(c.y + 12.0);
    }
    if let Some(&child) = children.first()
        && let Ok(mut text) = texts.get_mut(child)
        && text.0 != line
    {
        text.0 = line;
    }
    **vis = Visibility::Inherited;
}

pub(crate) fn draw_map_edges(
    mut gizmos: Gizmos,
    state: Res<UiState>,
    cam: Res<CameraControl>,
    terrain: Res<TerrainCache>,
    exploration: Res<Exploration>,
) {
    let navigation_height = terrain.navigation_height.max(MAP_HEIGHT);
    let g = &state.game;
    let map = g.map();
    let reachable: BTreeSet<String> = g.destinations().into_iter().map(|(n, _)| n).collect();
    let selected = state.inspected.as_deref();
    let route = selected
        .map(|id| shortest_route(map, &g.position, id))
        .unwrap_or_default();
    for e in &map.edges {
        let on_route = route
            .windows(2)
            .any(|pair| (pair[0] == e.a && pair[1] == e.b) || (pair[1] == e.a && pair[0] == e.b));
        if !on_route && !state.show_graph {
            continue;
        }

        let (Some(na), Some(nb)) = (map.node(&e.a), map.node(&e.b)) else {
            continue;
        };
        let (pa, pb) = (map_point(na, &terrain), map_point(nb, &terrain));
        if !on_route && !(exploration.known(pa) && exploration.known(pb)) {
            continue;
        }
        let lit = on_route || reachable.contains(&e.a) && reachable.contains(&e.b);
        let color = if lit { GOLD } else { edge_color(e.kind) };
        gizmos.line(
            pa.extend(navigation_height),
            pb.extend(navigation_height),
            color,
        );
        if matches!(e.kind, EdgeKind::Tram | EdgeKind::Train) {
            // Draw express lines thicker: offset copies ~1 screen pixel apart.
            let n = (pb - pa).perp().normalize_or_zero() * cam.zoom;
            gizmos.line(
                (pa + n).extend(navigation_height),
                (pb + n).extend(navigation_height),
                color,
            );
            gizmos.line(
                (pa - n).extend(navigation_height),
                (pb - n).extend(navigation_height),
                color,
            );
        }
    }
}
