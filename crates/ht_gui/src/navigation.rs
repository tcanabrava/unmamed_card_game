//! Overview, place inspection and movement previews. No changes to game rules.
use crate::prelude::*;
use bevy::asset::RenderAssetUsages;
use bevy::image::ImageSampler;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use bevy::ui::RelativeCursorPosition;
use std::collections::BTreeMap;

#[derive(Resource, Default)]
pub(crate) struct NavigationView {
    stamp: String,
    image: Option<Handle<Image>>,
    /// Camera pose the minimap's view outline was drawn for.
    camera: Option<bevy::math::Affine3A>,
}
#[derive(Component)]
pub(crate) struct NavigationRoot;
#[derive(Component)]
pub(crate) struct Minimap;

pub(crate) fn shortest_route(map: &ht_core::data::Map, from: &str, to: &str) -> Vec<String> {
    if map.node(from).is_none() || map.node(to).is_none() {
        return Vec::new();
    }
    if map.navigation.is_some() {
        return if from == to {
            vec![from.to_string()]
        } else if map.distance_metres(from, to).is_some() {
            vec![from.to_string(), to.to_string()]
        } else {
            Vec::new()
        };
    }
    let mut previous = BTreeMap::from([(from.to_string(), None)]);
    let mut queue = VecDeque::from([from.to_string()]);
    while let Some(node) = queue.pop_front() {
        if node == to {
            break;
        }
        for neighbour in map.neighbours(&node) {
            if !previous.contains_key(neighbour) {
                previous.insert(neighbour.clone(), Some(node.clone()));
                queue.push_back(neighbour.clone());
            }
        }
    }
    if !previous.contains_key(to) {
        return Vec::new();
    }
    let mut result = vec![to.to_string()];
    while let Some(parent) = previous[result.last().unwrap()].as_ref() {
        result.push(parent.clone());
    }
    result.reverse();
    result
}

pub(crate) fn place_badge(kind: &str) -> &'static str {
    match kind {
        "university" => "[U]",
        "residence" | "cheap_residence" | "friend" => "[H]",
        "job" => "[€]",
        "restaurant" => "[F]",
        "bar" => "[B]",
        "hub" => "[T]",
        "abandoned" => "[A]",
        "bridge" => "[V]",
        _ => "[S]",
    }
}

/// Inspection never moves the player; explain what currently permits travel.
pub(crate) fn travel_status(phase: &Phase, current: bool, connected: bool) -> UiText {
    if current {
        return match phase {
            Phase::Move { .. } => msg("ui-stay-here-to-choose-an-action"),
            Phase::Node => msg("ui-choose-an-action"),
            Phase::Encounter(_) => msg("ui-finish-the-encounter"),
            _ => msg("ui-current-place"),
        };
    }
    match phase {
        Phase::Bus => msg("ui-roll-movement-first"),
        Phase::Move { .. } if !connected => {
            msg("ui-no-route-connects-this-place-to-your-current-stop")
        }
        Phase::Move { .. } => msg("ui-travel-ends-movement"),
        Phase::Node => msg("ui-finish-this-turn-first"),
        Phase::Encounter(_) => msg("ui-finish-the-encounter-first"),
        Phase::Draft { .. } => msg("ui-choose-your-reward-first"),
        Phase::FinalExam(_) => msg("ui-defence-in-progress"),
        Phase::GameOver { .. } => msg("ui-run-ended-alternate"),
    }
}


fn minimap_pixels(
    state: &UiState,
    exploration: &Exploration,
    terrain: &TerrainCache,
    camera: &Camera,
    tf: &GlobalTransform,
    window: &Window,
) -> Vec<u8> {
    let mut image = MinimapImage::ground(exploration, &terrain.minimap).unwrap();
    let g = &state.game;
    for node in &g.map().nodes {
        if !map_place_visible(state, node, exploration, terrain) { continue; }
        let p = map_point(node, terrain);
        let visible = exploration.visible(p);
        if exploration.known(p) {
            image.dot(p, 1, [145, 165, 175, 255]);
        }
        if visible && (g.node_enemies.contains_key(&node.id) || g.police == node.id) {
            image.dot(
                p,
                5,
                if g.police == node.id {
                    [100, 160, 255, 255]
                } else {
                    [255, 90, 80, 255]
                },
            );
        }
        if node.id == g.map().exit {
            image.cross(p, 3, [255, 210, 65, 255]);
        }
    }
    image.segments(&terrain.route_segments, exploration, [255, 213, 65, 255]);
    image.segments(&terrain.ride_segments, exploration, [0, 235, 235, 255]);
    image.view_footprint(
        camera,
        tf,
        [
            Vec2::new(0., TOP),
            Vec2::new(window.width() - RIGHT, TOP),
            Vec2::new(window.width() - RIGHT, window.height() - CARD_PEEK),
            Vec2::new(0., window.height() - CARD_PEEK),
        ],
        terrain.navigation_height.max(MAP_HEIGHT),
        [220, 230, 235, 255],
    );
    if let Some(player) = exploration.player {
        image.dot(player, 4, [5, 20, 30, 255]);
        image.dot(player, 2, [50, 245, 245, 255]);
    }
    image.pixels
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn update_navigation(
    mut commands: Commands,
    state: Res<UiState>,
    exploration: Res<Exploration>,
    terrain: Res<TerrainCache>,
    fonts: Option<Res<Fonts>>,
    window: Single<&Window>,
    camera: Single<(&Camera, &GlobalTransform), With<CityCamera>>,
    mut view: ResMut<NavigationView>,
    mut images: ResMut<Assets<Image>>,
    roots: Query<Entity, With<NavigationRoot>>,
) {
    let Some(fonts) = fonts else {
        return;
    };
    let Some(bounds) = exploration.bounds() else {
        return;
    };
    let stamp = format!(
        "{}:{}:{}:{}:{:?}:{:?}:{}:{:?}:{:?}:{}",
        state.game.seed,
        state.game.round,
        state.game.map_index,
        state.game.position,
        state.game.phase,
        state.inspected,
        exploration.revision,
        Vec2::new(window.width(), window.height()),
        (&state.finder.filter, &state.finder.extra_filters),
        state.finder.page
    );
    let stamp = format!("{stamp}:{:?}", state.game.travel_mode);
    let rebuild = view.stamp != stamp;
    // Redraw only when something on it changed: the view outline follows
    // the camera, routes live in the terrain cache.
    let camera_pose = camera.1.affine();
    if rebuild || terrain.is_changed() || view.camera != Some(camera_pose) {
        view.camera = Some(camera_pose);
        let pixels = minimap_pixels(&state, &exploration, &terrain, camera.0, camera.1, &window);
        if let Some(handle) = &view.image
            && let Some(mut image) = images.get_mut(handle)
        {
            image.data = Some(pixels);
        } else {
            let mut image = Image::new(
                Extent3d {
                    width: MINI as u32,
                    height: MINI as u32,
                    depth_or_array_layers: 1,
                },
                TextureDimension::D2,
                pixels,
                TextureFormat::Rgba8UnormSrgb,
                RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
            );
            image.sampler = ImageSampler::linear();
            view.image = Some(images.add(image));
        }
    }
    if !rebuild {
        return;
    }
    for root in &roots {
        commands.entity(root).despawn();
    }
    commands
        .spawn((
            NavigationRoot,
            Node {
                position_type: PositionType::Absolute,
                width: Val::Percent(100.),
                height: Val::Percent(100.),
                ..default()
            },
            GlobalZIndex(3),
            Pickable::IGNORE,
        ))
        .with_children(|root| {
            root.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(16.),
                    top: Val::Px(TOP + 38.),
                    width: Val::Px(248.),

                    padding: UiRect::all(Val::Px(12.)),
                    row_gap: Val::Px(6.),
                    flex_direction: FlexDirection::Column,
                    border_radius: BorderRadius::all(Val::Px(9.)),
                    ..default()
                },
                MapUiBlocker,
                BackgroundColor(Color::srgba(0.025, 0.04, 0.065, 0.97)),
            ))
            .with_children(|container| {
                container.spawn(Node {
                    flex_direction: FlexDirection::Column, row_gap: Val::Px(6.), ..default()
                }).with_children(|mini| {
                mini.spawn(bold(&fonts, msg("ui-map-n"), 13., TEXT));
                mini.spawn((
                    Minimap,
                    ImageNode::new(view.image.as_ref().unwrap().clone()),
                    Node {
                        width: Val::Px(MINI as f32),
                        height: Val::Px(MINI as f32),
                        min_height: Val::Px(MINI as f32),
                        flex_shrink: 0.,
                        ..default()
                    },
                    RelativeCursorPosition::default(),
                ));
                mini.spawn(text(
                    &fonts,
                    if let Some(scale) = terrain.map_units_per_metre {
                        let size = bounds.size() / scale / 1000.;
                        msg("minimap-extent")
                            .arg("percent", (exploration.fraction() * 100.).round())
                            .arg("width", (f64::from(size.x) * 10.).round() / 10.)
                            .arg("height", (f64::from(size.y) * 10.).round() / 10.)
                    } else {
                        msg("minimap-explored")
                            .arg("percent", (exploration.fraction() * 100.).round())
                    },
                    12.,
                    DIM,
                ));
                button(
                    mini,
                    &fonts,
                    msg("ui-find-me-c"),
                    Some(UiAction::FindPlayer),
                );

                });

            });

        });
    view.stamp = stamp;
}

pub(crate) fn handle_minimap(
    buttons: Res<ButtonInput<MouseButton>>,
    exploration: Res<Exploration>,
    mut cam: ResMut<CameraControl>,
    minimaps: Query<&RelativeCursorPosition, With<Minimap>>,
) {
    if !buttons.pressed(MouseButton::Left) {
        return;
    }
    let Some(bounds) = exploration.bounds() else {
        return;
    };
    for cursor in &minimaps {
        if cursor.cursor_over()
            && let Some(uv) = cursor.normalized
        {
            let p = MiniProjection::new(bounds).unproject((uv + Vec2::splat(0.5)) * MINI as f32);
            cam.target = Some(p.clamp(bounds.min, bounds.max));
            cam.pan = Vec2::ZERO;
            cam.press = None;
        }
    }
}

pub(crate) fn animate_player(
    time: Res<Time>,
    mut pulses: Query<&mut Transform, With<PlayerPulse>>,
) {
    let scale = 24. * (1. + (time.elapsed_secs() * 3.).sin() * 0.12);
    for mut transform in &mut pulses {
        transform.scale = Vec3::splat(scale);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn inspection_guidance_distinguishes_preview_arrival_and_disconnected_routes() {
        assert!(travel_status(&Phase::Bus, false, true).contains("Roll movement"));
        assert!(travel_status(&Phase::Move { steps: 3 }, false, true).contains("ends movement"));
        assert!(travel_status(&Phase::Move { steps: 3 }, false, false).contains("No route"));
        assert!(travel_status(&Phase::Move { steps: 3 }, true, true).contains("Stay here"));
        assert!(travel_status(&Phase::Node, true, true).contains("Choose an action"));
        assert!(travel_status(&Phase::Node, false, true).contains("Finish this turn"));
        assert!(travel_status(&Phase::Draft { choices: vec![] }, false, true).contains("reward"));
    }

    #[test]
    fn minimap_preserves_aspect_north_and_world_round_trip() {
        let bounds = MapBounds {
            min: Vec2::new(-200., -800.),
            max: Vec2::new(1800., 3200.),
        };
        let map = MiniProjection::new(bounds);
        let sw = map.project(bounds.min);
        let ne = map.project(bounds.max);
        assert!(sw.y > ne.y);
        assert!(((ne.x - sw.x) / (sw.y - ne.y) - 0.5).abs() < 0.001);
        for p in [
            bounds.min,
            bounds.max,
            (bounds.min + bounds.max) * 0.5,
            Vec2::ZERO,
        ] {
            assert!(map.unproject(map.project(p)).distance(p) < 0.001);
        }
        let center = map.unproject((Vec2::ZERO + Vec2::splat(0.5)) * MINI as f32);
        assert!(center.distance((bounds.min + bounds.max) * 0.5) < 0.001);
    }
    #[test]
    fn previews_use_the_same_stop_cost_as_game_travel() {
        let data =
            ht_core::GameData::load(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/data"))
                .unwrap();
        let map = &data.maps[0];
        let distances = map.distances(&map.start);
        for node in map.nodes.iter().step_by(11) {
            let route = shortest_route(map, &map.start, &node.id);
            if let Some(metres) = map.distance_metres(&map.start, &node.id) {
                assert_eq!(
                    distances[&node.id],
                    metres.div_ceil(map.navigation.as_ref().unwrap().metres_per_point)
                );
                assert_eq!(route.first(), Some(&map.start));
                assert_eq!(route.last(), Some(&node.id));
            } else {
                assert_eq!(route.len() - 1, distances[&node.id] as usize);
            }
        }
        assert!(shortest_route(map, &map.start, "missing").is_empty());
    }
    #[test]
    fn remembered_enemy_does_not_leak_into_minimap() {
        let data = Arc::new(
            ht_core::GameData::load(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/data"))
                .unwrap(),
        );
        let mut game = Game::new(data.clone(), 1);
        game.node_enemies.clear();
        game.police.clear();
        let here = world(game.map().node(&game.position).unwrap().pos);
        let far = game
            .map()
            .nodes
            .iter()
            .find(|n| world(n.pos).distance(here) > SIGHT * 3.)
            .unwrap()
            .clone();
        game.node_enemies
            .insert(far.id.clone(), "aggressive_drunk".into());
        let mut lo = Vec2::splat(f32::MAX);
        let mut hi = Vec2::splat(f32::MIN);
        for n in &game.map().nodes {
            lo = lo.min(world(n.pos));
            hi = hi.max(world(n.pos));
        }
        let bounds = MapBounds {
            min: lo - Vec2::splat(450.),
            max: hi + Vec2::splat(450.),
        };
        let state = UiState {
            game,
            data,
            dirty: true,
            map_dirty: true,
            log: VecDeque::new(),
            selected: vec![],
            picked: None,
            last_size: Vec2::ZERO,
            recenter: false,
            turn_marker: (0, 0),
            inspected: None,
            finder: PlaceFinder::default(),
        };
        let mut exploration = Exploration::default();
        exploration.reveal(1, "city".into(), bounds, world(far.pos));
        exploration.reveal(1, "city".into(), bounds, here);
        assert!(exploration.known(world(far.pos)) && !exploration.visible(world(far.pos)));
        let terrain = TerrainCache::default();
        let camera = Camera::default();
        let tf = GlobalTransform::IDENTITY;
        let window = Window::default();
        let pixels = minimap_pixels(&state, &exploration, &terrain, &camera, &tf, &window);
        assert!(!pixels.chunks_exact(4).any(|p| p == [255, 90, 80, 255]));
        exploration.reveal(1, "city".into(), bounds, world(far.pos));
        let pixels = minimap_pixels(&state, &exploration, &terrain, &camera, &tf, &window);
        assert!(pixels.chunks_exact(4).any(|p| p == [255, 90, 80, 255]));
    }
}

#[cfg(test)]
mod privacy_tests {
    use super::*;
    #[test]
    fn remote_actor_reports_do_not_reveal_locations() {
        let data =
            ht_core::GameData::load(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/data"))
                .unwrap();
        let map = &data.maps[0];
        let node = &map.nodes[0];
        for line in [
            format!("The Police are at {}.", node.name),
            format!("The Politician passes a law at {}: A new law.", node.name),
            format!("  A threat appears at {}.", node.name),
        ] {
            assert_eq!(fog_log_line(&line, map, |_| true), line);
            assert!(!fog_log_line(&line, map, |_| false).contains(&node.name));
        }
        assert_eq!(
            fog_log_line("The Police found you.", map, |_| false),
            "The Police found you."
        );
    }
    #[test]
    fn building_footprints_take_priority_over_area_anchors() {
        let data =
            ht_core::GameData::load(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/data"))
                .unwrap();
        let map = &data.maps[0];
        let mut terrain = TerrainCache::default();
        let fingerprint = ht_terrain::baked::map_fingerprint(map);
        let anchors = crate::terrain_view::city_anchors(fingerprint);
        assert_eq!(anchors.len(), 12);
        for (id, p, _, _, _) in anchors {
            terrain.anchors.insert(id.to_string(), world(*p));
            let node = map.node(id).unwrap();
            assert_eq!(map_point(node, &terrain), world(node.pos));
            let mut legacy = node.clone();
            legacy.building = None;
            assert_eq!(map_point(&legacy, &terrain), world(*p));
        }
    }
}
