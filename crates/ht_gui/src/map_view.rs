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
    assets: Option<ResMut<MarkerAssets>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    roots: Query<Entity, With<MapRoot>>,
    mut cache: ResMut<MapEntityCache>,
    mut clear: ResMut<ClearColor>,
) {
    let (Some(fonts), Some(mut assets)) = (fonts, assets) else {
        return;
    };
    if !state.map_dirty {
        return;
    }
    state.map_dirty = false;
    let key = (
        Arc::as_ptr(&state.data) as usize,
        state.game.seed,
        state.game.map_index,
    );
    if cache.key != Some(key) {
        for r in &roots {
            commands.entity(r).despawn();
        }
        cache.nodes.clear();
        cache.root = None;
        cache.key = Some(key);
    }
    let navigation_height = terrain.navigation_height.max(MAP_HEIGHT);
    let pal = palette(&state.game.season().id);
    clear.0 = pal.background;
    let state = &*state;
    let g = &state.game;
    let map = g.map();
    let destinations: std::collections::BTreeMap<_, _> = g.destinations().into_iter().collect();
    let reachable: BTreeSet<String> = destinations.keys().cloned().collect();
    let moving = matches!(g.phase, Phase::Move { .. });

    let root_entity = if let Some(entity) = cache.root {
        entity
    } else {
        let entity = commands
            .spawn((
                MapRoot,
                Transform::default(),
                Visibility::default(),
                Node {
                    position_type: PositionType::Absolute,
                    width: Val::Percent(100.),
                    height: Val::Percent(100.),
                    ..default()
                },
                GlobalZIndex(-1),
                Pickable::IGNORE,
            ))
            .id();
        cache.root = Some(entity);
        entity
    };
    let mut retained = BTreeSet::new();
    commands.entity(root_entity)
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

                retained.insert(n.id.clone());
                let signature=format!("{:?}",(known,visible,selected,reachable_stop,moving && reachable_stop,destinations.get(&n.id),node_role(state,n,&exploration,&terrain,reachable_stop),node_tags(state,&pal,&n.id),g.position==n.id,n.id==g.position && matches!(&g.phase,Phase::Encounter(e) if e.enemy==state.data.config.police_enemy),n.id==g.position && matches!(g.phase,Phase::Encounter(_)),&g.season().id));
                if cache.nodes.get(&n.id).is_some_and(|(old,_)|old==&signature) {continue;}
                if let Some((_,entity))=cache.nodes.remove(&n.id) {root.commands().entity(entity).despawn();}
                let mut group=root.spawn((Transform::default(),Visibility::Inherited,Node {position_type:PositionType::Absolute,width:Val::Percent(100.),height:Val::Percent(100.),..default()},Pickable::IGNORE));
                cache.nodes.insert(n.id.clone(),(signature,group.id()));
                group.with_children(|root| {
                let role = node_role(state, n, &exploration, &terrain, reachable_stop);
                let p = map_point(n, &terrain);
                let navigation_height = if known {
                    n.building
                        .as_ref()
                        .map_or(navigation_height, |b| b.roof_z + 6.)
                } else {
                    navigation_height
                };
                let street = n.kind == "street";
                let encounter_here=n.id==g.position && matches!(g.phase,Phase::Encounter(_));
                let police_encounter=matches!(&g.phase,Phase::Encounter(e) if e.enemy==state.data.config.police_enemy);
                let hostile = visible && (g.node_enemies.contains_key(&n.id) || (encounter_here && !police_encounter));
                let police = visible && (g.police == n.id || (encounter_here && police_encounter));
                let here = g.position == n.id;
                let official = visible && g.politician == n.id;
                let can_go = moving && reachable.contains(&n.id);
                let fill = if here {
                    PLAYER_COLOR
                } else if hostile {
                    BAD
                } else if police {
                    Color::srgb(0.4, 0.65, 1.)
                } else if official {
                    Color::srgb(0.98, 0.68, 0.25)
                } else if !known {
                    Color::srgb(0.55, 0.6, 0.65)
                } else {
                    node_color(&n.kind)
                };
                let accent = if selected {
                    GOLD
                } else if here {
                    PLAYER_COLOR
                } else if can_go {
                    pal.accent
                } else {
                    Color::srgb(0.84, 0.86, 0.88)
                };
                let piece = if here {
                    MarkerPiece::Player
                } else if hostile {
                    MarkerPiece::Enemy
                } else if police {
                    MarkerPiece::Police
                } else if official {
                    MarkerPiece::Official
                } else if n.id == map.exit {
                    MarkerPiece::Goal
                } else if g.student.home.as_deref() == Some(n.id.as_str()) {
                    MarkerPiece::Home
                } else {
                    MarkerPiece::Sign(place_symbol(&n.kind, known))
                };
                root.spawn((
                    MapMarker { role },
                    Transform::from_translation(p.extend(navigation_height)),
                    Visibility::default(),
                    Pickable::IGNORE,
                ))
                .with_children(|marker| {
                    assets.spawn(marker, &mut materials, piece, fill, accent, Vec3::ZERO);
                    if here && (hostile || police) {
                        assets.spawn(
                            marker,
                            &mut materials,
                            if hostile {
                                MarkerPiece::Enemy
                            } else {
                                MarkerPiece::Police
                            },
                            if hostile {
                                BAD
                            } else {
                                Color::srgb(0.4, 0.65, 1.)
                            },
                            Color::srgb(0.95, 0.95, 0.95),
                            Vec3::NEG_X * 45.,
                        );
                    }
                });
                let mut y = role.radius() + 6.;
                let stops = destinations.get(&n.id).copied();
                let mut label = if here {
                    format!("YOU · {}", n.name)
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
                        stops
                            .map(|d| format!(" · {d} point{}", if d == 1 { "" } else { "s" }))
                            .unwrap_or_default()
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
                });
            }
        });
    let removed: Vec<_> = cache
        .nodes
        .keys()
        .filter(|id| !retained.contains(*id))
        .cloned()
        .collect();
    for id in removed {
        if let Some((_, entity)) = cache.nodes.remove(&id) {
            commands.entity(entity).despawn();
        }
    }
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub(crate) fn project_map_labels(
    cam: Res<CameraControl>,
    window: Single<&Window>,
    camera: Single<(&Camera, &GlobalTransform), With<CityCamera>>,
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
                With<ScrollablePanel>,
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
    camera: Single<(&Camera, &GlobalTransform), With<CityCamera>>,
    mut tip: Single<(&mut Node, &mut Visibility, &Children), With<Tooltip>>,
    mut texts: Query<&mut Text>,
) {
    let (camera, tf) = *camera;
    let found = if pointer_over_ui(&hover, &ui_nodes) {
        None
    } else {
        window
            .cursor_position()
            .and_then(|p| node_at_screen(&state, &exploration, &terrain, p, cam.zoom, camera, tf))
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
            line += &format!(" · {d} point{}", if d == 1 { "" } else { "s" });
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
    fn map_nodes_are_reused_and_new_markers_are_sized_before_their_first_frame() {
        use bevy::camera::CameraProjection;
        let (state, fog, terrain) = setup();
        let mut app = App::new();
        app.add_plugins(bevy::transform::TransformPlugin)
            .insert_resource(state)
            .insert_resource(fog)
            .insert_resource(terrain)
            .init_resource::<MapEntityCache>()
            .init_resource::<CameraControl>()
            .init_resource::<ClearColor>()
            .init_resource::<Assets<Mesh>>()
            .init_resource::<Assets<Image>>()
            .init_resource::<Assets<StandardMaterial>>()
            .insert_resource(Fonts {
                regular: default(),
                bold: default(),
            })
            .add_systems(Startup, setup_markers)
            .add_systems(Update, rebuild_map)
            .add_systems(
                PostUpdate,
                size_markers.before(bevy::transform::TransformSystems::Propagate),
            );
        let mut camera = Camera::default();
        camera.computed.target_info = Some(bevy::camera::RenderTargetInfo {
            physical_size: UVec2::new(1600, 960),
            scale_factor: 1.,
        });
        camera.computed.clip_from_view = PerspectiveProjection {
            aspect_ratio: 1600. / 960.,
            ..default()
        }
        .get_clip_from_view();
        let here = world(
            app.world()
                .resource::<UiState>()
                .game
                .map()
                .node("gare")
                .unwrap()
                .pos,
        )
        .extend(MAP_HEIGHT);
        app.world_mut().spawn((
            CityCamera,
            camera,
            Transform::from_translation(here + Vec3::new(0., -500., 800.))
                .looking_at(here, Vec3::Y),
        ));
        app.update();
        let before = app.world().resource::<MapEntityCache>().nodes.clone();
        assert!(!before.is_empty());
        let marker_entities: Vec<_> = app
            .world_mut()
            .query_filtered::<Entity, With<MapMarker>>()
            .iter(app.world())
            .collect();
        assert!(!marker_entities.is_empty());
        for entity in marker_entities {
            if app.world().get::<Visibility>(entity)==Some(&Visibility::Hidden) {continue;}
            let transform = app.world().get::<Transform>(entity).unwrap();
            assert_ne!(transform.scale, Vec3::ONE);
            assert_eq!(
                app.world()
                    .get::<GlobalTransform>(entity)
                    .unwrap()
                    .to_scale_rotation_translation()
                    .0,
                transform.scale
            );
        }
        app.world_mut().resource_mut::<UiState>().map_dirty = true;
        app.update();
        assert_eq!(app.world().resource::<MapEntityCache>().nodes, before);
        app.world_mut()
            .resource_mut::<UiState>()
            .dispatch(UiAction::Hand(0));
        assert!(!app.world().resource::<UiState>().map_dirty);
        app.update();
        assert_eq!(app.world().resource::<MapEntityCache>().nodes, before);
        app.world_mut()
            .resource_mut::<UiState>()
            .dispatch(UiAction::Inspect("gare".into()));
        app.update();
        let after = &app.world().resource::<MapEntityCache>().nodes;
        assert!(
            before
                .iter()
                .filter(|(id, (_, entity))| after.get(*id).is_some_and(|(_, next)| next != entity))
                .count()
                <= 2
        );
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
    fn overview_picking_does_not_select_hidden_local_markers() {
        let (mut state, mut exploration, terrain) = setup();
        let node = state
            .game
            .map()
            .nodes
            .iter()
            .find(|n| {
                n.kind == "bar" && n.id != state.game.position && n.id != state.game.map().exit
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

/// The selected destination is a footprint, not just a pin above anonymous scenery.
pub(crate) fn draw_destination_building(
    mut gizmos: Gizmos,
    state: Res<UiState>,
    exploration: Res<Exploration>,
) {
    let Some(node) = state
        .inspected
        .as_deref()
        .and_then(|id| state.game.map().node(id))
    else {
        return;
    };
    if !exploration.known(world(node.pos)) {
        return;
    }
    let Some(building) = &node.building else {
        return;
    };
    for ring in &building.rings {
        for i in 0..ring.len() {
            gizmos.line(
                world(ring[i]).extend(building.roof_z + 0.6),
                world(ring[(i + 1) % ring.len()]).extend(building.roof_z + 0.6),
                GOLD,
            );
        }
    }
    gizmos.circle(
        Isometry3d::from_translation(world(building.access).extend(building.access_z + 1.)),
        4.,
        GOLD,
    );
}

pub(crate) fn draw_boarding_stops(
    mut gizmos: Gizmos,
    terrain: Res<TerrainCache>,
    exploration: Res<Exploration>,
) {
    for point in &terrain.boarding_markers {
        if exploration.known(Vec2::new(point[0], point[1])) {
            gizmos.circle(
                Isometry3d::from_translation(Vec3::from(*point)),
                4.,
                PLAYER_COLOR,
            );
        }
    }
}
