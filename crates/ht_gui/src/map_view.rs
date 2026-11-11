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

/// A screen-readable label with explicit importance, independent of its text.
#[derive(Component)]
pub(crate) struct MapLabel {
    id: String,
    at: Vec3,
    offset: f32,
    role: MapRole,
    fallback_size: Vec2,
    previous: Option<Vec2>,
}

pub(crate) fn map_label(
    parent: &mut ChildSpawnerCommands,
    font: &Handle<Font>,
    s: &str,
    size: f32,
    color: Color,
    at: Vec2,
    offset: f32,
    role: MapRole,
    navigation_height: f32,
    owner: &str,
    key: &str,
) {
    let width = (s.chars().count() as f32 * size * 0.65 + 10.).min(320.);
    parent.spawn((
        MapLabel {
            id: format!("{owner}:{key}"),
            at: at.extend(navigation_height + 2.),
            offset,
            role,
            fallback_size: Vec2::new(width, size * 1.3 + 4.),
            previous: None,
        },
        Node {
            position_type: PositionType::Absolute,
            max_width: Val::Px(320.),
            padding: UiRect::axes(Val::Px(5.), Val::Px(2.)),
            ..default()
        },
        BackgroundColor(Color::srgba(0., 0., 0., 0.72)),
        Hoverable {
            base: Color::srgba(0., 0., 0., 0.72),
            hover: Color::srgba(0., 0., 0., 0.95),
        },
        UiAction::Inspect(owner.to_string()),
        children![(
            Text::new(s),
            TextFont::from_font_size(size).with_font(font.clone()),
            TextColor(color),
            Pickable::IGNORE
        )],
    ));
}

pub(crate) fn node_role(
    state: &UiState,
    node: &ht_core::data::MapNode,
    exploration: &Exploration,
    terrain: &TerrainCache,
    reachable: bool,
) -> MapRole {
    let g = &state.game;
    let visible = exploration.visible(map_point(node, terrain));
    if node.id == g.position {
        MapRole::Player
    } else if state.inspected.as_deref() == Some(&node.id) {
        MapRole::Selected
    } else if visible && (g.node_enemies.contains_key(&node.id) || g.police == node.id) {
        MapRole::Threat
    } else if node.id == g.map().exit {
        MapRole::Goal
    } else if g.student.home.as_deref() == Some(&node.id) {
        MapRole::Home
    } else if visible && g.politician == node.id {
        MapRole::Official
    } else if reachable && !exploration.known(map_point(node, terrain)) {
        MapRole::Reachable
    } else if matches!(node.kind.as_str(), "hub" | "university") {
        MapRole::Landmark
    } else if reachable {
        MapRole::Reachable
    } else if node.kind == "street" {
        MapRole::Street
    } else {
        MapRole::Place
    }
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
                if !known
                    && !reachable_stop
                    && n.id != map.exit
                    && g.student.home.as_deref() != Some(&n.id)
                    && !selected
                {
                    continue;
                }

                let role = node_role(state, n, &exploration, &terrain, reachable_stop);
                let p = map_point(n, &terrain);
                let street = n.kind == "street";
                let hostile = visible && g.node_enemies.contains_key(&n.id);
                let police = visible && g.police == n.id;
                let here = g.position == n.id;
                let can_go = moving && reachable.contains(&n.id);
                let r = role.radius();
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
                root.spawn((
                    MapMarker { role },
                    Transform::from_translation(p.extend(navigation_height)),
                    Visibility::default(),
                    Pickable::IGNORE,
                ))
                .with_children(|marker| {
                    if let Some((c, w)) = ring {
                        marker.spawn((
                            Mesh3d(assets.circle.clone()),
                            MeshMaterial3d(materials.add(StandardMaterial {
                                base_color: c,
                                unlit: true,
                                ..default()
                            })),
                            Transform::default().with_scale(Vec3::splat(r + w)),
                            Pickable::IGNORE,
                        ));
                    }
                    marker.spawn((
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
                        Transform::from_translation(Vec3::Z * 0.1).with_scale(Vec3::splat(r)),
                        Pickable::IGNORE,
                    ));
                    if here {
                        marker.spawn((
                            PlayerPulse,
                            Mesh3d(assets.circle.clone()),
                            MeshMaterial3d(materials.add(StandardMaterial {
                                base_color: PLAYER_COLOR.with_alpha(0.4),
                                alpha_mode: AlphaMode::Blend,
                                unlit: true,
                                ..default()
                            })),
                            Transform::from_translation(Vec3::Z * 0.2).with_scale(Vec3::splat(24.)),
                            Pickable::IGNORE,
                        ));
                    }
                });
                let mut y = role.radius() + 6.;
                let stops = g
                    .destinations()
                    .iter()
                    .find(|(id, _)| id == &n.id)
                    .map(|(_, d)| *d);
                let mut label = if here {
                    format!("● YOU · {}", n.name)
                } else if !known && g.student.home.as_deref() == Some(&n.id) {
                    "⌂ Home · unexplored".into()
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
                if role == MapRole::Goal && known {
                    label = format!("⚑ {label}");
                }
                if role == MapRole::Home && known {
                    label = format!("⌂ {label}");
                }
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
                        if matches!(role, MapRole::Threat | MapRole::Official) {
                            MapRole::Place
                        } else {
                            role
                        },
                        navigation_height,
                        &n.id,
                        "name",
                    );
                    y += 22.;
                }
                if known {
                    for (index, (tag, color)) in
                        node_tags(state, &pal, &n.id).into_iter().enumerate()
                    {
                        if tag.contains("exit") && role == MapRole::Goal
                            || tag == "⌂ home" && role == MapRole::Home
                        {
                            continue;
                        }
                        let tag_role = if tag == "⌂ home" {
                            MapRole::Home
                        } else if tag.contains("exit") {
                            MapRole::Goal
                        } else if tag == "POLICE"
                            || g.node_enemies
                                .get(&n.id)
                                .is_some_and(|id| state.data.enemies[id].name == tag)
                        {
                            MapRole::Threat
                        } else if tag == "politician" {
                            MapRole::Official
                        } else {
                            MapRole::Notice
                        };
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
                            tag_role,
                            navigation_height,
                            &n.id,
                            &format!("tag-{index}"),
                        );
                        y += 21.;
                    }
                }
            }
        });
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub(crate) fn project_map_labels(
    cam: Res<CameraControl>,
    window: Single<&Window>,
    camera: Single<(&Camera, &GlobalTransform), With<Camera3d>>,
    mut labels: Query<
        (
            Entity,
            &mut MapLabel,
            &mut Node,
            &mut Visibility,
            &ComputedNode,
        ),
        Without<MapMarker>,
    >,
    mut markers: Query<(&MapMarker, &mut Transform, &mut Visibility), Without<MapLabel>>,
    blockers: Query<
        (
            &ComputedNode,
            &UiGlobalTransform,
            &Node,
            Has<PlayerIndicator>,
            Has<Tooltip>,
            Option<&Visibility>,
        ),
        (
            Or<(
                With<MapUiBlocker>,
                With<PlacePanel>,
                With<FanCard>,
                With<Tooltip>,
            )>,
            Without<MapLabel>,
            Without<MapMarker>,
        ),
    >,
    mut gizmos: Gizmos,
) {
    let (camera, transform) = *camera;
    let viewport = Rect::from_corners(
        Vec2::new(12., TOP + 30.),
        Vec2::new(
            (window.width() - RIGHT - 12.).max(12.),
            (window.height() - CARD_PEEK - 14.).max(TOP + 30.),
        ),
    );
    let mut reserved = Vec::new();
    for (node, global, style, player, tooltip, visibility) in &blockers {
        if node.is_empty() || visibility == Some(&Visibility::Hidden) {
            continue;
        }
        let rect = if (player || tooltip)
            && let (Val::Px(x), Val::Px(y)) = (style.left, style.top)
        {
            Rect::from_corners(
                Vec2::new(x, y),
                Vec2::new(x, y) + node.size() * node.inverse_scale_factor(),
            )
        } else {
            ui_bounds(node, global)
        };
        reserved.push(rect);
    }
    for (marker, mut tf, mut visibility) in &mut markers {
        let point = camera.world_to_viewport(transform, tf.translation);
        let unit = camera.world_to_viewport(transform, tf.translation + Vec3::X);
        if marker.role.marker_visible(cam.zoom)
            && let (Ok(point), Ok(unit)) = (point, unit)
        {
            let pixels_per_unit = point.distance(unit).max(0.001);
            tf.scale = Vec3::splat(1. / pixels_per_unit);
            *visibility = Visibility::Inherited;
        } else {
            *visibility = Visibility::Hidden;
        }
    }
    let mut candidates = Vec::new();
    for (_, label, _, _, measured) in &labels {
        if !label.role.label_visible(cam.zoom) {
            continue;
        }
        if let Ok(point) = camera.world_to_viewport(transform, label.at) {
            let size = if measured.is_empty() {
                label.fallback_size
            } else {
                measured.size() * measured.inverse_scale_factor()
            };
            candidates.push(LabelCandidate {
                id: label.id.clone(),
                anchor: point,
                size,
                preferred: Vec2::new(12., label.offset),
                previous: label.previous,
                role: label.role,
            });
        }
    }
    let placed: std::collections::BTreeMap<_, _> = place_labels(candidates, viewport, &reserved)
        .into_iter()
        .map(|label| (label.id, label.rect))
        .collect();
    for (_, mut label, mut node, mut visibility, _) in &mut labels {
        if let Some(rect) = placed.get(&label.id) {
            node.left = Val::Px(rect.min.x);
            node.top = Val::Px(rect.min.y);
            *visibility = Visibility::Inherited;
            if let Ok(anchor) = camera.world_to_viewport(transform, label.at) {
                label.previous = Some(rect.min - anchor);
                let end = anchor.clamp(rect.min, rect.max);
                if anchor.distance(end) > 12.
                    && let Ok(ray) = camera.viewport_to_world(transform, end)
                    && let Some(distance) =
                        ray.intersect_plane(Vec3::Z * label.at.z, InfinitePlane3d::new(Vec3::Z))
                {
                    gizmos.line(
                        label.at,
                        ray.get_point(distance),
                        Color::srgba(0.8, 0.86, 0.9, 0.4),
                    );
                }
            }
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

#[cfg(test)]
mod layout_privacy_tests {
    use super::*;
    fn setup() -> (UiState, Exploration, TerrainCache) {
        let data = Arc::new(
            GameData::load(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/data")).unwrap(),
        );
        let game = Game::new(data.clone(), 1867);
        let mut lo = Vec2::splat(f32::MAX);
        let mut hi = Vec2::splat(f32::MIN);
        for n in &game.map().nodes {
            lo = lo.min(world(n.pos));
            hi = hi.max(world(n.pos));
        }
        let mut exploration = Exploration::default();
        exploration.reveal(
            game.seed,
            "city".into(),
            MapBounds {
                min: lo - Vec2::splat(450.),
                max: hi + Vec2::splat(450.),
            },
            world(game.map().node(&game.position).unwrap().pos),
        );
        (
            UiState {
                game,
                data,
                inspected: None,
                finder: PlaceFinder::default(),
                show_graph: false,
                dirty: true,
                map_dirty: true,
                log: VecDeque::new(),
                selected: vec![],
                picked: None,
                last_size: Vec2::ZERO,
                recenter: false,
                turn_marker: (0, 0),
            },
            exploration,
            TerrainCache::default(),
        )
    }
    #[test]
    fn hidden_actors_cannot_promote_remembered_places_into_overview_threat_markers() {
        let (mut state, mut exploration, terrain) = setup();
        let here = exploration.player.unwrap();
        let far = state
            .game
            .map()
            .nodes
            .iter()
            .find(|n| n.id != state.game.map().exit && world(n.pos).distance(here) > SIGHT * 3.)
            .unwrap()
            .clone();
        let bounds = exploration.bounds().unwrap();
        exploration.reveal(state.game.seed, "city".into(), bounds, world(far.pos));
        exploration.reveal(state.game.seed, "city".into(), bounds, here);
        state
            .game
            .node_enemies
            .insert(far.id.clone(), "aggressive_drunk".into());
        state.game.police = far.id.clone();
        assert!(exploration.known(world(far.pos)) && !exploration.visible(world(far.pos)));
        assert_ne!(
            node_role(&state, &far, &exploration, &terrain, false),
            MapRole::Threat
        );
        exploration.reveal(state.game.seed, "city".into(), bounds, world(far.pos));
        assert_eq!(
            node_role(&state, &far, &exploration, &terrain, false),
            MapRole::Threat
        );
    }
    #[test]
    fn overview_picking_does_not_select_hidden_street_markers() {
        let (mut state, mut exploration, terrain) = setup();
        let node = state
            .game
            .map()
            .nodes
            .iter()
            .find(|n| {
                n.kind == "street" && n.id != state.game.position && n.id != state.game.map().exit
            })
            .unwrap()
            .clone();
        state.game.phase = Phase::Bus;
        state.game.node_enemies.clear();
        state.game.police.clear();
        state.game.politician.clear();
        exploration.reveal(
            state.game.seed,
            "city".into(),
            exploration.bounds().unwrap(),
            world(node.pos),
        );
        assert_eq!(
            node_at(&state, &exploration, &terrain, world(node.pos), MIN_ZOOM),
            Some(node.id.clone())
        );
        assert_ne!(
            node_at(&state, &exploration, &terrain, world(node.pos), MAX_ZOOM),
            Some(node.id)
        );
    }
    #[test]
    fn movement_keeps_known_landmarks_but_does_not_identify_unknown_ones() {
        let (mut state, mut exploration, terrain) = setup();
        state.game.node_enemies.clear();
        state.game.police.clear();
        state.game.politician.clear();
        let here = exploration.player.unwrap();
        let landmark = state
            .game
            .map()
            .nodes
            .iter()
            .find(|n| {
                n.kind == "hub"
                    && n.id != state.game.map().exit
                    && world(n.pos).distance(here) > SIGHT * 3.
            })
            .unwrap()
            .clone();
        assert!(!exploration.known(world(landmark.pos)));
        assert_eq!(
            node_role(&state, &landmark, &exploration, &terrain, true),
            MapRole::Reachable
        );
        exploration.reveal(
            state.game.seed,
            "city".into(),
            exploration.bounds().unwrap(),
            world(landmark.pos),
        );
        assert_eq!(
            node_role(&state, &landmark, &exploration, &terrain, true),
            MapRole::Landmark
        );
    }
}
