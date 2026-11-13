//! Overview, place inspection and movement previews. No changes to game rules.
use crate::prelude::*;
use bevy::asset::RenderAssetUsages;
use bevy::image::ImageSampler;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use bevy::ui::RelativeCursorPosition;
use std::collections::BTreeMap;

pub(crate) const PLAYER_COLOR: Color = Color::srgb(0.2, 0.95, 0.95);
const MINI: usize = 184;
#[derive(Resource, Default)]
pub(crate) struct NavigationView {
    stamp: String,
    image: Option<Handle<Image>>,
    timer: f32,
}
#[derive(Component)]
pub(crate) struct NavigationRoot;
#[derive(Component)]
pub(crate) struct Minimap;
#[derive(Component)]
pub(crate) struct PlayerIndicator;
#[derive(Component)]
pub(crate) struct PlayerPulse;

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
fn travel_status(phase: &Phase, current: bool, connected: bool) -> UiText {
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

fn inspector(
    root: &mut ChildSpawnerCommands,
    fonts: &Fonts,
    state: &UiState,
    exploration: &Exploration,
    terrain: &TerrainCache,
    height: f32,
) {
    root.spawn((
        ScrollablePanel,
        ScrollPosition::default(),
        Node {
            position_type: PositionType::Absolute,
            left: Val::Px(16.),
            top: Val::Px(TOP + 346.),
            width: Val::Px(282.),
            max_height: Val::Px((height - TOP - 346. - CARD_PEEK - 24.).max(130.)),
            overflow: Overflow::scroll_y(),
            flex_direction: FlexDirection::Column,
            padding: UiRect::all(Val::Px(12.)),
            row_gap: Val::Px(7.),
            border_radius: BorderRadius::all(Val::Px(9.)),
            ..default()
        },
        BackgroundColor(Color::srgba(0.025, 0.04, 0.065, 0.96)),
    ))
    .with_children(|outer| {
        outer
            .spawn(Node {
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(7.),
                flex_shrink: 0.,
                ..default()
            })
            .with_children(|panel| {
                let g = &state.game;
                let selected = state.inspected.as_deref().and_then(|id| g.map().node(id));
                let Some(node) = selected else {
                    place_finder(panel, fonts, state, exploration, terrain);
                    return;
                };
                let known = exploration.known(map_point(node, terrain));
                panel.spawn(text(
                    fonts,
                    if node.id == g.position {
                        msg("ui-current-place-alternate")
                    } else {
                        msg("ui-destination-preview")
                    },
                    11.,
                    PLAYER_COLOR,
                ));
                panel.spawn(bold(
                    fonts,
                    if known {
                        msg("place-badge")
                            .arg("badge", place_badge(&node.kind))
                            .arg("place", place_name(g, &node.id))
                    } else {
                        msg("ui-unexplored-stop")
                    },
                    18.,
                    TEXT,
                ));
                let (location, hint) = location_description(terrain, &node.id, known);
                panel.spawn(text(fonts, location, 11., DIM));
                if let Some(hint) = hint {
                    panel.spawn(text(fonts, hint, 11., DIM));
                }
                if exploration.visible(map_point(node, terrain)) {
                    if let Some(enemy) = g.node_enemies.get(&node.id) {
                        panel.spawn(bold(
                            fonts,
                            msg("threat-name").arg(
                                "name",
                                content("enemy", enemy, "name", &state.data.enemies[enemy].name),
                            ),
                            13.,
                            BAD,
                        ));
                    }
                    if g.police == node.id {
                        panel.spawn(bold(fonts, msg("ui-police-present"), 13., BAD));
                    }
                }
                if node.id != g.position && g.map().distance_metres(&g.position, &node.id).is_some()
                {
                    let points = g.travel_distances()[&node.id];
                    panel.spawn(bold(
                        fonts,
                        msg("journey-cost")
                            .arg("journey", journey_text(g, &node.id))
                            .arg("count", points),
                        13.,
                        PLAYER_COLOR,
                    ));
                }
                let connected = g.map().distance_metres(&g.position, &node.id).is_some();
                panel.spawn(text(
                    fonts,
                    travel_status(&g.phase, node.id == g.position, connected),
                    12.,
                    TEXT,
                ));
                if g.destinations().iter().any(|(id, _)| id == &node.id) {
                    button(
                        panel,
                        fonts,
                        if node.id == g.position {
                            msg("ui-stay-here")
                        } else {
                            msg("ui-travel-here")
                        },
                        Some(UiAction::Travel(node.id.clone())),
                    );
                } else if matches!(g.phase, Phase::Move { .. }) && connected {
                    panel.spawn(text(
                        fonts,
                        msg("ui-beyond-this-turn-s-travel-allowance"),
                        12.,
                        DIM,
                    ));
                }

                panel.spawn(text(fonts, &terrain.route_notice, 11., GOLD));

                panel
                    .spawn(Node {
                        column_gap: Val::Px(6.),
                        ..default()
                    })
                    .with_children(|controls| {
                        chip(
                            controls,
                            fonts,
                            msg("ui-places"),
                            Some(UiAction::CloseInspection),
                            false,
                        );
                        chip(
                            controls,
                            fonts,
                            msg("ui-show-on-map"),
                            Some(UiAction::Locate(node.id.clone())),
                            false,
                        );
                    });
                if known {
                    let kind = state.data.node_types.get(&node.kind);
                    if let Some(kind) = kind {
                        panel.spawn(text(
                            fonts,
                            content("node-type", &node.kind, "name", &kind.name),
                            14.,
                            GOLD,
                        ));
                        for (index, action) in kind.actions.iter().enumerate() {
                            let action_name = content(
                                "action",
                                &format!("{}-{index}", node.kind),
                                "label",
                                &action.label,
                            );
                            let label = if action.cost > 0 {
                                msg("action-cost")
                                    .arg("action", action_name)
                                    .arg("cost", g.scaled_cost(action.cost))
                            } else {
                                action_name
                            };
                            panel.spawn(text(
                                fonts,
                                msg("place-action").arg("action", label),
                                12.,
                                TEXT,
                            ));
                            if !action.effects.is_empty() {
                                panel.spawn(text(fonts, effects_text(&action.effects), 11., DIM));
                            }
                        }
                    }
                    if exploration.visible(map_point(node, terrain)) {
                        if let Some(id) = g.node_enemies.get(&node.id) {
                            let enemy = &state.data.enemies[id];
                            panel.spawn(bold(
                                fonts,
                                msg("threat-name")
                                    .arg("name", content("enemy", id, "name", &enemy.name)),
                                14.,
                                BAD,
                            ));
                            panel.spawn(text(
                                fonts,
                                content("enemy", id, "text", &enemy.text),
                                12.,
                                TEXT,
                            ));
                            panel.spawn(text(
                                fonts,
                                msg("threat-stats")
                                    .arg("resolve", enemy.resolve)
                                    .arg("patience", enemy.patience),
                                12.,
                                BAD,
                            ));
                        }
                        if g.police == node.id {
                            panel.spawn(bold(
                                fonts,
                                msg("ui-police-a-visit-can-trigger-an-encounter"),
                                13.,
                                Color::srgb(0.5, 0.7, 1.),
                            ));
                        }
                    } else {
                        panel.spawn(text(
                            fonts,
                            msg("ui-outside-sight-threat-positions-are-unknown"),
                            12.,
                            DIM,
                        ));
                    }
                } else {
                    panel.spawn(text(
                        fonts,
                        msg("ui-travel-here-to-discover-its-places-and-threats"),
                        13.,
                        DIM,
                    ));
                }
                if g.travel_mode == ht_core::data::TravelMode::Transit
                    && let Some(j) = g.map().transit_journey(&g.position, &node.id)
                    && let Some(t) = g.map().navigation.as_ref().and_then(|n| n.transit.as_ref())
                {
                    for leg in &j.legs {
                        if let ht_core::data::TransitLeg::Ride { rides } = leg
                            && let Some((&first, &last)) = rides.first().zip(rides.last())
                        {
                            let a = &t.rides[first];
                            let b = &t.rides[last];
                            let from = if exploration.known(world(a.from_access)) {
                                UiText::from(a.from_stop.as_str())
                            } else {
                                msg("ui-unexplored-stop-alternate")
                            };
                            let to = if exploration.known(world(b.to_access)) {
                                UiText::from(b.to_stop.as_str())
                            } else {
                                msg("ui-unexplored-stop-alternate")
                            };
                            panel.spawn(text(
                                fonts,
                                msg("transit-leg")
                                    .arg("mode", msg(format!("mode-{}", a.mode)))
                                    .arg("line", a.line.as_str())
                                    .arg("from", from)
                                    .arg("to", to),
                                12.,
                                PLAYER_COLOR,
                            ));
                        }
                    }
                }
                let route = shortest_route(g.map(), &g.position, &node.id);
                let stops = g.travel_distances().get(&node.id).copied().unwrap_or(0);
                if node.id == g.position {
                    panel.spawn(bold(fonts, msg("ui-you-are-here"), 13., PLAYER_COLOR));
                } else if !route.is_empty() {
                    panel.spawn(bold(
                        fonts,
                        msg("distance-away")
                            .arg("distance", msg("distance-points").arg("count", stops)),
                        14.,
                        PLAYER_COLOR,
                    ));
                    let mut modes = Vec::new();
                    for pair in route.windows(2) {
                        if let Some(edge) = g.map().edges.iter().find(|edge| {
                            (edge.a == pair[0] && edge.b == pair[1])
                                || (edge.b == pair[0] && edge.a == pair[1])
                        }) {
                            let mode = match edge.kind {
                                EdgeKind::Walk => "walk",
                                EdgeKind::Bus => "bus",
                                EdgeKind::Tram => "tram",
                                EdgeKind::Train => "train",
                            };
                            if modes.last() != Some(&mode) {
                                modes.push(mode);
                            }
                        }
                    }
                    panel.spawn(text(
                        fonts,
                        if g.travel_mode == ht_core::data::TravelMode::Transit {
                            journey_text(g, &node.id)
                        } else if let Some(m) = g.map().distance_metres(&g.position, &node.id) {
                            msg("journey-street-cost").arg("metres", m).arg(
                                "unit",
                                g.map().navigation.as_ref().unwrap().metres_per_point,
                            )
                        } else {
                            msg("route-modes").arg(
                                "modes",
                                text_list(
                                    modes.into_iter().map(|mode| msg(format!("mode-{mode}"))),
                                ),
                            )
                        },
                        12.,
                        TEXT,
                    ));
                }
            });
    });
}

/// Square overview with preserved aspect ratio (letterboxed, north up).
#[derive(Clone, Copy)]
pub(crate) struct MiniProjection {
    bounds: MapBounds,
    scale: f32,
    offset: Vec2,
}
impl MiniProjection {
    pub fn new(bounds: MapBounds) -> Self {
        let scale = (MINI as f32 - 12.) / bounds.size().max_element();
        let offset = (Vec2::splat(MINI as f32) - bounds.size() * scale) * 0.5;
        Self {
            bounds,
            scale,
            offset,
        }
    }
    pub fn project(self, p: Vec2) -> Vec2 {
        self.offset + Vec2::new(p.x - self.bounds.min.x, self.bounds.max.y - p.y) * self.scale
    }
    pub fn unproject(self, p: Vec2) -> Vec2 {
        let local = (p - self.offset) / self.scale;
        Vec2::new(self.bounds.min.x + local.x, self.bounds.max.y - local.y)
    }
}
fn pixel(pixels: &mut [u8], p: Vec2, color: [u8; 4]) {
    let x = p.x.round() as i32;
    let y = p.y.round() as i32;
    if x >= 0 && y >= 0 && x < MINI as i32 && y < MINI as i32 {
        let i = (y as usize * MINI + x as usize) * 4;
        pixels[i..i + 4].copy_from_slice(&color);
    }
}
fn line(pixels: &mut [u8], a: Vec2, b: Vec2, color: [u8; 4]) {
    let steps = a.distance(b).ceil().min(2000.) as usize;
    for i in 0..=steps {
        pixel(pixels, a.lerp(b, i as f32 / steps.max(1) as f32), color);
    }
}
fn dot(pixels: &mut [u8], p: Vec2, r: i32, color: [u8; 4]) {
    for y in -r..=r {
        for x in -r..=r {
            if x * x + y * y <= r * r {
                pixel(pixels, p + Vec2::new(x as f32, y as f32), color);
            }
        }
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
    let bounds = exploration.bounds().unwrap();
    let projection = MiniProjection::new(bounds);
    let mut pixels = vec![0; MINI * MINI * 4];
    for y in 0..MINI {
        for x in 0..MINI {
            let p = projection.unproject(Vec2::new(x as f32, y as f32));
            let index = (y * MINI + x) * 4;
            let color = if bounds.contains(p) {
                let uv = bounds.uv(p).clamp(Vec2::ZERO, Vec2::splat(0.99999));
                let source = (1. - uv.y).min(0.99999) * 160.;
                let source = source as usize * 160 + (uv.x * 160.) as usize;
                let base = terrain
                    .minimap
                    .get(source)
                    .copied()
                    .unwrap_or([60, 90, 70, 255]);
                let brightness = if exploration.visible(p) {
                    0.9
                } else if exploration.known(p) {
                    0.35
                } else {
                    0.04
                };
                [
                    (base[0] as f32 * brightness) as u8,
                    (base[1] as f32 * brightness) as u8,
                    (base[2] as f32 * brightness) as u8,
                    255,
                ]
            } else {
                [8, 13, 23, 255]
            };
            pixels[index..index + 4].copy_from_slice(&color);
        }
    }
    let g = &state.game;
    // Explicit map boundary gives a size reference even before exploration.
    let corners = [
        bounds.min,
        Vec2::new(bounds.max.x, bounds.min.y),
        bounds.max,
        Vec2::new(bounds.min.x, bounds.max.y),
    ];
    for i in 0..4 {
        line(
            &mut pixels,
            projection.project(corners[i]),
            projection.project(corners[(i + 1) % 4]),
            [88, 106, 123, 255],
        );
    }
    for node in &g.map().nodes {
        let p = map_point(node, terrain);
        let visible = exploration.visible(p);
        if exploration.known(p) {
            dot(&mut pixels, projection.project(p), 1, [145, 165, 175, 255]);
        }
        if visible && (g.node_enemies.contains_key(&node.id) || g.police == node.id) {
            dot(
                &mut pixels,
                projection.project(p),
                5,
                if g.police == node.id {
                    [100, 160, 255, 255]
                } else {
                    [255, 90, 80, 255]
                },
            );
        }
        if node.id == g.map().exit {
            let p = projection.project(p);
            for i in -3..=3 {
                pixel(
                    &mut pixels,
                    p + Vec2::new(i as f32, 0.),
                    [255, 210, 65, 255],
                );
                pixel(
                    &mut pixels,
                    p + Vec2::new(0., i as f32),
                    [255, 210, 65, 255],
                );
            }
        }
    }
    for segment in &terrain.route_segments {
        let a = Vec2::new(segment[0][0], segment[0][1]);
        let b = Vec2::new(segment[1][0], segment[1][1]);
        if exploration.known(a) && exploration.known(b) {
            line(
                &mut pixels,
                projection.project(a),
                projection.project(b),
                [255, 213, 65, 255],
            );
        }
    }
    for segment in &terrain.ride_segments {
        let a = Vec2::new(segment[0][0], segment[0][1]);
        let b = Vec2::new(segment[1][0], segment[1][1]);
        if exploration.known(a) && exploration.known(b) {
            line(
                &mut pixels,
                projection.project(a),
                projection.project(b),
                [0, 235, 235, 255],
            );
        }
    }
    let height = terrain.navigation_height.max(MAP_HEIGHT);
    let screen = [
        Vec2::new(0., TOP),
        Vec2::new(window.width() - RIGHT, TOP),
        Vec2::new(window.width() - RIGHT, window.height() - CARD_PEEK),
        Vec2::new(0., window.height() - CARD_PEEK),
    ];
    let footprint: Option<Vec<Vec2>> = screen
        .into_iter()
        .map(|screen| {
            let ray = camera.viewport_to_world(tf, screen).ok()?;
            let distance = ray.intersect_plane(Vec3::Z * height, InfinitePlane3d::new(Vec3::Z))?;
            Some(projection.project(ray.get_point(distance).truncate()))
        })
        .collect();
    if let Some(points) = footprint {
        for i in 0..4 {
            line(
                &mut pixels,
                points[i],
                points[(i + 1) % 4],
                [220, 230, 235, 255],
            );
        }
    }
    if let Some(player) = exploration.player {
        let p = projection.project(player);
        dot(&mut pixels, p, 4, [5, 20, 30, 255]);
        dot(&mut pixels, p, 2, [50, 245, 245, 255]);
    }
    pixels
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
    time: Res<Time>,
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
    view.timer += time.delta_secs();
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
        state.finder.filter,
        state.finder.page
    );
    let stamp = format!("{stamp}:{:?}", state.game.travel_mode);
    let rebuild = view.stamp != stamp;
    if view.timer >= 0.1 || rebuild {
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
        view.timer = 0.;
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
                    width: Val::Px(208.),
                    padding: UiRect::all(Val::Px(12.)),
                    row_gap: Val::Px(6.),
                    flex_direction: FlexDirection::Column,
                    border_radius: BorderRadius::all(Val::Px(9.)),
                    ..default()
                },
                MapUiBlocker,
                BackgroundColor(Color::srgba(0.025, 0.04, 0.065, 0.97)),
            ))
            .with_children(|mini| {
                mini.spawn(bold(&fonts, msg("ui-map-n"), 13., TEXT));
                mini.spawn((
                    Minimap,
                    ImageNode::new(view.image.as_ref().unwrap().clone()),
                    Node {
                        width: Val::Px(MINI as f32),
                        height: Val::Px(MINI as f32),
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
            inspector(
                root,
                &fonts,
                &state,
                &exploration,
                &terrain,
                window.height(),
            );
            root.spawn((
                PlayerIndicator,
                MapUiBlocker,
                UiAction::FindPlayer,
                Node {
                    position_type: PositionType::Absolute,
                    padding: UiRect::axes(Val::Px(10.), Val::Px(6.)),
                    border_radius: BorderRadius::all(Val::Px(18.)),
                    ..default()
                },
                BackgroundColor(PLAYER_COLOR),
                GlobalZIndex(4),
                children![(
                    Text::new(""),
                    TranslatedText(msg("ui-you")),
                    TextFont::from_font_size(15.).with_font(fonts.bold.clone()),
                    TextColor(Color::srgb(0.02, 0.07, 0.1)),
                    Pickable::IGNORE
                )],
            ));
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

pub(crate) fn position_player_indicator(
    motion: Option<Res<TravelMotion>>,
    state: Res<UiState>,
    terrain: Res<TerrainCache>,
    window: Single<&Window>,
    camera: Single<(&Camera, &GlobalTransform), With<CityCamera>>,
    mut indicator: Query<(&mut Node, &Children), With<PlayerIndicator>>,
    mut texts: Query<&mut TranslatedText>,
) {
    let Some(node) = state.game.map().node(&state.game.position) else {
        return;
    };
    let position = motion.and_then(|m| m.position).unwrap_or_else(|| {
        map_point(node, &terrain).extend(
            node.building
                .as_ref()
                .map_or(terrain.navigation_height.max(MAP_HEIGHT) + 1., |b| {
                    b.roof_z + 7.
                }),
        )
    });
    let projected = camera.0.world_to_viewport(camera.1, position);
    let lo = Vec2::new(238., TOP + 52.);
    let hi = Vec2::new(
        (window.width() - RIGHT - 190.).max(lo.x),
        (window.height() - CARD_PEEK - 65.).max(lo.y),
    );
    let p = projected.unwrap_or((lo + hi) * 0.5);
    let clamped = p.clamp(lo, hi);
    let offscreen = projected.is_err() || p.distance(clamped) > 20.;
    for (mut node, children) in &mut indicator {
        node.left = Val::Px(clamped.x + 15.);
        node.top = Val::Px(clamped.y - 40.);
        if let Some(child) = children.first()
            && let Ok(mut text) = texts.get_mut(*child)
        {
            text.0 = if offscreen {
                let delta = p - clamped;
                let arrow = if delta.x.abs() > delta.y.abs() {
                    if delta.x > 0. { "→" } else { "←" }
                } else if delta.y > 0. {
                    "↓"
                } else {
                    "↑"
                };
                msg("player-offscreen").arg("arrow", arrow)
            } else {
                msg("ui-you")
            };
        }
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
