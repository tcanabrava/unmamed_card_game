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
) {
    parent.spawn((
        MapLabel {
            at: at.extend(MAP_HEIGHT + 2.0),
            offset,
            street,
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
                let p = world(n.pos);
                let street = n.kind == "street";
                let here = g.position == n.id;
                let can_go = moving && reachable.contains(&n.id);
                let r = if street { 9.0 } else { 15.0 };
                let mut fill = node_color(&n.kind);
                if moving && !can_go {
                    fill = fill.with_alpha(0.35);
                }
                let ring = if here {
                    Some((Color::WHITE, 7.0))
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
                        Transform::from_translation(p.extend(MAP_HEIGHT))
                            .with_scale(Vec3::splat(r + w)),
                        Pickable::IGNORE,
                    ));
                }
                root.spawn((
                    Mesh3d(assets.circle.clone()),
                    MeshMaterial3d(materials.add(StandardMaterial {
                        base_color: fill,
                        unlit: true,
                        alpha_mode: AlphaMode::Blend,
                        ..default()
                    })),
                    Transform::from_translation(p.extend(MAP_HEIGHT + 0.1))
                        .with_scale(Vec3::splat(r)),
                    Pickable::IGNORE,
                ));
                if here {
                    root.spawn((
                        Mesh3d(assets.circle.clone()),
                        MeshMaterial3d(materials.add(StandardMaterial {
                            base_color: INK,
                            unlit: true,
                            ..default()
                        })),
                        Transform::from_translation(p.extend(MAP_HEIGHT + 0.2))
                            .with_scale(Vec3::splat(r * 0.45)),
                        Pickable::IGNORE,
                    ));
                }

                let mut y = r + 6.0;
                let color = if moving && !can_go { DIM } else { TEXT };
                map_label(
                    root,
                    &fonts.bold,
                    &n.name,
                    if street { 11.0 } else { 13.0 },
                    color,
                    p,
                    y,
                    street,
                );
                y += 22.0;
                for (t, c) in node_tags(state, &pal, &n.id) {
                    map_label(root, &fonts.bold, &t, 12.0, c, p, y, false);
                    y += 21.0;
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
            && (!label.street || cam.zoom < STREET_LABEL_ZOOM)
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
        cursor_world(&window, camera, tf).and_then(|p| node_at(&state, p, cam.zoom))
    };
    let (node, vis, children) = &mut *tip;
    let Some(id) = found else {
        if **vis != Visibility::Hidden {
            **vis = Visibility::Hidden;
        }
        return;
    };
    let g = &state.game;
    let Some(n) = g.map().node(&id) else { return };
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

pub(crate) fn draw_map_edges(mut gizmos: Gizmos, state: Res<UiState>, cam: Res<CameraControl>) {
    let g = &state.game;
    let map = g.map();
    let reachable: BTreeSet<String> = g.destinations().into_iter().map(|(n, _)| n).collect();
    for e in &map.edges {
        let (Some(na), Some(nb)) = (map.node(&e.a), map.node(&e.b)) else {
            continue;
        };
        let (pa, pb) = (world(na.pos), world(nb.pos));
        let lit = reachable.contains(&e.a) && reachable.contains(&e.b);
        let color = if lit {
            Color::srgba(1.0, 1.0, 1.0, 0.9)
        } else {
            edge_color(e.kind)
        };
        gizmos.line(pa.extend(MAP_HEIGHT), pb.extend(MAP_HEIGHT), color);
        if matches!(e.kind, EdgeKind::Tram | EdgeKind::Train) {
            // Draw express lines thicker: offset copies ~1 screen pixel apart.
            let n = (pb - pa).perp().normalize_or_zero() * cam.zoom;
            gizmos.line(
                (pa + n).extend(MAP_HEIGHT),
                (pb + n).extend(MAP_HEIGHT),
                color,
            );
            gizmos.line(
                (pa - n).extend(MAP_HEIGHT),
                (pb - n).extend(MAP_HEIGHT),
                color,
            );
        }
    }
}
