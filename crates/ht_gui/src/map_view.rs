//! The city graph in world space: nodes, labels, tags, edges, tooltip.

use crate::prelude::*;

pub(crate) fn node_tags(state: &UiState, pal: &Palette, id: &str) -> Vec<(UiText, Color, MapRole)> {
    let g = &state.game;
    let mut tags = vec![];
    if g.student.home.as_deref() == Some(id) {
        tags.push((msg("map-home"), GOOD, MapRole::Home));
    }
    if g.map().exit == id {
        tags.push((msg("map-exit"), pal.accent, MapRole::Goal));
    }
    if g.police == id {
        tags.push((
            msg("map-police"),
            Color::srgb(0.45, 0.65, 1.),
            MapRole::Threat,
        ));
    }
    if g.politician == id {
        tags.push((
            msg("map-official"),
            Color::srgb(0.95, 0.75, 0.4),
            MapRole::Official,
        ));
    }
    if let Some(e) = g.node_enemies.get(id) {
        tags.push((
            msg("threat-name").arg(
                "name",
                content("enemy", e, "name", &state.data.enemies[e].name),
            ),
            BAD,
            MapRole::Threat,
        ));
    }
    if let Some(l) = g.laws.get(id) {
        tags.push((
            msg("map-law").arg(
                "law",
                content("law", &l.law, "name", &state.data.laws[&l.law].name),
            ),
            Color::srgb(0.9, 0.9, 0.55),
            MapRole::Notice,
        ));
    }
    tags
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

/// Labels as this game words them, by `MapLabel::id`, for translation.
#[derive(Resource, Default)]
pub(crate) struct MapLabelTexts(pub std::collections::BTreeMap<String, UiText>);

/// Describes every place worth showing to `ht_map_view`, which draws them.
pub(crate) fn rebuild_map(
    mut state: ResMut<UiState>,
    terrain: Res<TerrainCache>,
    exploration: Res<Exploration>,
    fonts: Option<Res<Fonts>>,
    mut scene: ResMut<MapScene>,
    mut texts: ResMut<MapLabelTexts>,
    mut clear: ResMut<ClearColor>,
) {
    let Some(fonts) = fonts else {
        return;
    };
    if !state.map_dirty {
        return;
    }
    state.map_dirty = false;
    scene.key = format!(
        "{:?}",
        (
            Arc::as_ptr(&state.data) as usize,
            state.game.seed,
            state.game.map_index,
        )
    );
    scene.font = fonts.bold.clone();
    let navigation_height = terrain.navigation_height.max(MAP_HEIGHT);
    let pal = palette(&state.game.season().id);
    clear.0 = pal.background;
    let state = &*state;
    let g = &state.game;
    let map = g.map();
    let destinations: std::collections::BTreeMap<_, _> = g.destinations().into_iter().collect();
    let reachable: BTreeSet<String> = destinations.keys().cloned().collect();
    let moving = matches!(g.phase, Phase::Move { .. });
    let mut places = Vec::new();
    texts.0.clear();
    for n in &map.nodes {
                if !map_place_visible(state, n, &exploration, &terrain) { continue; }
                let known = exploration.known(map_point(n, &terrain));
                let visible = exploration.visible(map_point(n, &terrain));
                let selected = state.inspected.as_deref() == Some(&n.id);
                let reachable_stop = reachable.contains(&n.id);
                if !known
                    && n.id != g.position
                    && !reachable_stop
                    && n.id != map.exit
                    && g.student.home.as_deref() != Some(&n.id)
                    && !selected
                {
                    continue;
                }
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
                let mut labels = Vec::new();
                let mut add = |text: UiText, size: f32, color: Color, role: MapRole, offset: f32, key: String| {
                    labels.push(SceneLabel { key: key.clone(), text: text.english(), size, color, role, offset });
                    texts.0.insert(format!("{}:{key}", n.id), text);
                };
                let mut y = role.radius() + 6.;
                let stops = destinations.get(&n.id).copied();
                let mut label=if here {msg("map-player-place").arg("place",place_name(g,&n.id))}
                else if !known && g.student.home.as_deref()==Some(&n.id) {msg("map-home-unknown")}
                else if !known && n.id==map.exit {msg("map-goal-unknown")}
                else if !known {msg("map-explore")}
                else {msg("map-place-distance").arg("badge",place_badge(&n.kind)).arg("place",place_name(g,&n.id))
                    .arg("distance",stops.map_or_else(UiText::default,|d|msg("map-distance").arg("count",d)))};
                if role==MapRole::Goal && known {label=msg("map-goal-label").arg("place",label);}
                if role==MapRole::Home && known {label=msg("map-home-label").arg("place",label);}
                if selected && !here {label=msg("map-selected").arg("place",label);}
                if !street || here || selected || can_go {
                    add(
                        label,
                        if here { 16. } else { 12. },
                        if here {
                            PLAYER_COLOR
                        } else if can_go {
                            GOLD
                        } else {
                            TEXT
                        },
                        if matches!(role, MapRole::Threat | MapRole::Official) {
                            MapRole::Place
                        } else {
                            role
                        },
                        y,
                        "name".into(),
                    );
                    y += 22.;
                }
                if known {
                    for (index, (tag, color, tag_role)) in
                        node_tags(state, &pal, &n.id).into_iter().enumerate()
                    {
                        if tag_role==MapRole::Goal && role==MapRole::Goal || tag_role==MapRole::Home && role==MapRole::Home {continue;}
                        if !visible && !matches!(tag_role,MapRole::Home|MapRole::Goal) {continue;}
                        add(tag, 13., color, tag_role, y, format!("tag-{index}"));
                        y += 21.;
                    }
                }
                // Place names and tags are available in the hover tooltip, never as persistent map text.
                labels.retain(|label| label.role == MapRole::Notice);
                places.push(ScenePlace {
                    id: n.id.clone(),
                    position: p.extend(navigation_height),
                    role,
                    piece,
                    fill,
                    accent,
                    travels: here,
                    companion: (here && (hostile || police)).then(|| if hostile {
                        (MarkerPiece::Enemy, BAD)
                    } else {
                        (MarkerPiece::Police, Color::srgb(0.4, 0.65, 1.))
                    }),
                    labels,
                });
    }
    scene.places = places;
    scene.revision += 1;
}

/// New map labels become clickable and translatable.
pub(crate) fn decorate_map_labels(
    mut commands: Commands,
    texts: Res<MapLabelTexts>,
    labels: Query<(Entity, &MapLabel, &Children), Added<MapLabel>>,
) {
    for (entity, label, children) in &labels {
        commands.entity(entity).insert((
            Hoverable {
                base: Color::srgba(0., 0., 0., 0.72),
                hover: Color::srgba(0., 0., 0., 0.95),
            },
            UiAction::Inspect(label.owner.clone()),
        ));
        if let (Some(&child), Some(text)) = (children.first(), texts.0.get(&label.id)) {
            commands.entity(child).insert(TranslatedText(text.clone()));
        }
    }
}

/// Where map labels may go: inside the visible map, clear of panels and cards.
#[allow(clippy::type_complexity)]
pub(crate) fn describe_label_obstacles(
    window: Single<&Window>,
    mut obstacles: ResMut<LabelObstacles>,
    blockers: Query<
        (
            &ComputedNode,
            &UiGlobalTransform,
            &Node,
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
) {
    let viewport = Rect::from_corners(
        Vec2::new(12., TOP + 30.),
        Vec2::new(
            (window.width() - RIGHT - 12.).max(12.),
            (window.height() - CARD_PEEK - 14.).max(TOP + 30.),
        ),
    );
    let mut reserved = Vec::new();
    for (node, global, style, tooltip, visibility) in &blockers {
        if node.is_empty() || visibility == Some(&Visibility::Hidden) {
            continue;
        }
        let rect = if tooltip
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
    obstacles.viewport = viewport;
    obstacles.reserved = reserved;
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
    mut texts: Query<&mut TranslatedText>,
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
            return Some(msg("map-tooltip-unexplored"));
        }
        let kind = state
            .data
            .node_types
            .get(&n.kind)
            .map(|t| t.name.as_str())
            .unwrap_or(&n.kind);
        let line = msg("map-tooltip-place")
            .arg("place", place_name(g, &id))
            .arg("kind", content("node-type", &n.kind, "name", kind))
            .arg(
                "distance",
                g.destinations()
                    .into_iter()
                    .find(|(x, _)| *x == id)
                    .map_or_else(UiText::default, |(_, d)| {
                        msg("map-distance").arg("count", d)
                    }),
            );
        let (location, hint) = location_description(&terrain, &id, true);
        Some(text_list(std::iter::once(line).chain(std::iter::once(location)).chain(hint)))
    });
    let line = game_line.or_else(|| {
        if state.finder.filter != PlaceFilter::All || pointer_over_ui(&hover, &ui_nodes) || cam.zoom >= STREET_LABEL_ZOOM {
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
            .map(|(_, place)| {
                msg("map-tooltip-scenery")
                    .arg("place", place.name.as_str())
                    .arg(
                        "kind",
                        content("scenery", &place.kind, "name", place.kind.as_str()),
                    )
            })
    });
    let Some(line) = line else {
        **vis = Visibility::Hidden;
        return;
    };
    if let Some(c) = window.cursor_position() {
        node.width = Val::Px(240_f32.min((window.width() - 16.).max(1.)));
        node.left = Val::Px((c.x + 14.).min((window.width() - 248.).max(8.)));
        node.top = Val::Px((c.y + 12.).min((window.height() - 180.).max(TOP)));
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
    fn current_player_is_described_even_before_destination_fog_is_revealed() {
        let (mut state, _, terrain) = setup();
        state.game.phase = Phase::Node;
        let id = state.game.position.clone();
        let mut app = App::new();
        app.insert_resource(state).insert_resource(terrain)
            .init_resource::<Exploration>().init_resource::<MapScene>()
            .init_resource::<MapLabelTexts>().init_resource::<ClearColor>()
            .insert_resource(Fonts { regular: default(), bold: default() })
            .add_systems(Update, rebuild_map);
        app.update();
        assert!(app.world().resource::<MapScene>().places.iter()
            .any(|place| place.id == id && place.travels && place.role == MapRole::Player));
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
            .init_resource::<MapScene>()
            .init_resource::<MapLabelTexts>()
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
            .add_systems(Update, (rebuild_map, sync_map_scene).chain())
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
            if app.world().get::<Visibility>(entity) == Some(&Visibility::Hidden) {
                continue;
            }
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
