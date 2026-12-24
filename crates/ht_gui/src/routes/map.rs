use super::{Action, Phase, Screen, Session, ui};
use bevy::{prelude::*, ui::RelativeCursorPosition};
use ht_core::GameData;
use ht_map_view::{
    CameraControl, CityCamera, CitySource, CityView, MAP_HEIGHT, MapLighting, MapPointer, MapRole,
    MapScene, MarkerPiece, SceneLabel, ScenePlace, world,
};
use ht_routes::{Encounter, Kind, ROUTES, Stop};
use ht_terrain::{Season, baked::map_fingerprint};
use std::collections::BTreeMap;

const GARE: &str = "gare";
const ROUTE_COLOR: Color = Color::srgb(0.27, 0.79, 0.73);

#[derive(Resource)]
pub(super) struct RouteCity {
    bytes: &'static [u8],
    anchors: BTreeMap<&'static str, Vec3>,
}

impl RouteCity {
    pub(super) fn load(data: &GameData) -> Result<Self, String> {
        let map = data.maps.first().ok_or("Route mode needs a city map.")?;
        let key = map_fingerprint(map);
        let bytes = crate::terrain_view::city_bytes(key)
            .ok_or("The route city is missing from the baked map data.")?;
        let baked = crate::terrain_view::city_anchors(key);
        let mut anchors = BTreeMap::new();
        for id in std::iter::once(GARE).chain(
            ROUTES
                .iter()
                .flat_map(|route| route.stops.iter().map(|stop| stop.map_node)),
        ) {
            let node = map
                .node(id)
                .ok_or_else(|| format!("The route city is missing the map anchor '{id}'."))?;
            let pos = baked
                .iter()
                .find(|anchor| anchor.0 == id)
                .map_or(node.pos, |anchor| anchor.1);
            let ground = crate::terrain_view::city_ground(key, id);
            anchors.insert(
                id,
                world(pos).extend(crate::map_view::marker_height(node, ground)),
            );
        }
        Ok(Self { bytes, anchors })
    }

    fn at(&self, stop: Stop) -> Vec3 {
        self.anchors[stop.map_node]
    }
}

pub(super) fn city_source(
    session: Res<Session>,
    art: Res<RouteCity>,
    mut city: ResMut<CityView>,
    mut lighting: ResMut<MapLighting>,
) {
    let season = session.play().map_or(Season::Summer, |run| {
        Season::from_id(&run.season().name().to_ascii_lowercase())
    });
    if city.source.as_ref().map(|source| source.season) != Some(season) {
        city.source = Some(CitySource {
            key: "authored-routes".into(),
            bytes: art.bytes.into(),
            season,
        });
    }
    let profile = if session.play().is_some_and(|run| run.time() == "Night") {
        MapLighting::night(season)
    } else {
        MapLighting::season(season)
    };
    lighting.set_if_neq(MapLighting {
        ambient_occlusion: false,
        ..profile
    });
}

pub(super) fn pointer(
    session: Res<Session>,
    playback: Res<crate::battle_feedback::BattlePlayback>,
    panels: Query<&RelativeCursorPosition, With<ui::Panel>>,
    mut pointer: ResMut<MapPointer>,
    mut camera: ResMut<CameraControl>,
) {
    let open = matches!(session.screen, Screen::Choose { .. })
        || session
            .play()
            .is_some_and(|run| matches!(run.phase, Phase::Travel));
    let open = open && !playback.busy();
    pointer.enabled = open;
    pointer.over_ui = panels.iter().any(RelativeCursorPosition::cursor_over);
    camera.active = open;
    if !open || pointer.over_ui {
        camera.press = None;
    }
}

#[derive(Resource, Default)]
pub(super) struct Journey(Option<usize>);

impl Journey {
    pub(super) fn busy(&self) -> bool {
        self.0.is_some()
    }
}

fn current(session: &Session) -> &'static str {
    session
        .play()
        .and_then(|run| {
            run.visited
                .checked_sub(1)
                .map(|index| run.route.stops[index].map_node)
        })
        .unwrap_or(GARE)
}

pub(super) fn click(
    session: Res<Session>,
    pointer: Res<MapPointer>,
    scene: Res<MapScene>,
    labels: Query<(
        &ht_map_view::MapLabel,
        &ComputedNode,
        &UiGlobalTransform,
        &InheritedVisibility,
    )>,
    art: Res<RouteCity>,
    city: Res<CityView>,
    mut journey: ResMut<Journey>,
    mut motion: ResMut<ht_map_view::TravelMotion>,
    camera: Single<(&Camera, &GlobalTransform), With<CityCamera>>,
) {
    if journey.busy() {
        return;
    }
    let Some(position) = pointer.clicked else {
        return;
    };
    // Labels are projected into screen space above the fog. Use the actual
    // laid-out bounds, since the label placer may move them away from a pawn.
    let label = labels
        .iter()
        .find(|(_, node, transform, visibility)| {
            visibility.get()
                && !node.is_empty()
                && ht_map_view::ui_bounds(node, transform).contains(position)
        })
        .map(|(label, ..)| label.owner.as_str());
    let Some((index, stop)) = session.options().into_iter().find(|(index, _)| {
        let id = index.to_string();
        if let Some(owner) = label {
            return owner == id;
        }
        scene
            .places
            .iter()
            .find(|place| place.id == id)
            .is_some_and(|next| {
                ht_map_view::marker_hit_rect(camera.0, camera.1, next.position, next.role, false)
                    .is_some_and(|rect| rect.contains(position))
            })
    }) else {
        return;
    };
    let from = current(&session);
    let groups = crate::terrain_view::walking_groups(
        &session.data.maps[0],
        &city.streets,
        from,
        stop.map_node,
    );
    motion.start(ht_map_view::order_travel_path(
        art.anchors[from],
        art.at(stop),
        groups,
    ));
    journey.0 = Some(index);
}

pub(super) fn walk(
    mut session: ResMut<Session>,
    city: Res<CityView>,
    art: Res<RouteCity>,
    mut exploration: ResMut<ht_map_view::Exploration>,
    mut journey: ResMut<Journey>,
    mut motion: ResMut<ht_map_view::TravelMotion>,
    time: Res<Time>,
    mut camera: ResMut<CameraControl>,
) {
    let Some(bounds) = city.bounds else { return };
    if matches!(session.screen, Screen::Country) {
        if exploration.bounds().is_some() {
            exploration.reset_run();
        }
        return;
    }
    if journey.busy() {
        motion.tick(time.delta_secs());
        if let Some(position) = motion.position {
            camera.target = Some(position.truncate());
            camera.focus_height = position.z;
        }
        if !motion.busy()
            && let Some(index) = journey.0.take()
        {
            session.apply(Action::Walk(index));
        }
    } else {
        motion.place(art.anchors[current(&session)]);
    }
    if (!journey.busy() || motion.reveal_due)
        && let Some(position) = motion.position
    {
        exploration.reveal(session.seed, "routes".into(), bounds, position.truncate());
    }
    let destinations = if let Some(index) = journey.0 {
        session
            .options()
            .into_iter()
            .filter(|(candidate, _)| *candidate == index)
            .map(|(_, stop)| art.at(stop).truncate())
            .collect()
    } else {
        session
            .options()
            .into_iter()
            .map(|(_, stop)| art.at(stop).truncate())
            .collect()
    };
    exploration.set_destination_previews(destinations);
}

pub(super) fn labels(
    window: Single<&Window>,
    panels: Query<(&ComputedNode, &UiGlobalTransform), With<ui::Panel>>,
    mut obstacles: ResMut<ht_map_view::LabelObstacles>,
) {
    obstacles.viewport = Rect::from_corners(
        Vec2::splat(8.),
        Vec2::new(window.width(), window.height()) - Vec2::splat(8.),
    );
    obstacles.reserved = panels
        .iter()
        .filter(|(node, _)| !node.is_empty())
        .map(|(node, global)| ht_map_view::ui_bounds(node, global))
        .collect();
}

pub(super) fn scene(
    session: Res<Session>,
    art: Res<RouteCity>,
    city: Res<CityView>,
    fonts: Res<ui::RouteFonts>,
    mut camera: ResMut<CameraControl>,
    mut markers: ResMut<MapScene>,
    mut frame: Local<Option<(u64, u64, bool)>>,
    journey: Res<Journey>,
    mut overlay: ResMut<ht_map_view::RouteOverlay>,
    window: Single<&Window>,
) {
    let Some(bounds) = city.bounds else { return };
    let key = (session.revision, city.revision, journey.busy());
    if *frame == Some(key) {
        return;
    }
    *frame = Some(key);
    let at = art.anchors[current(&session)];
    camera.bounds = Some(bounds);
    camera.ground_height = city.navigation_height.max(MAP_HEIGHT);
    camera.focus_height = at.z;
    // Keep the overview within the baked city and centre the local area.
    let fit =
        (bounds.size() / Vec2::new(window.width(), window.height()).max(Vec2::ONE)).min_element();
    camera.max_zoom = fit.clamp(ht_map_view::MIN_ZOOM, 2.5);
    let options = session.options();
    let mut places = Vec::new();
    if !matches!(session.screen, Screen::Country) {
        let (min, max) = options
            .iter()
            .map(|(_, stop)| art.at(*stop).truncate())
            .fold((at.truncate(), at.truncate()), |(min, max), point| {
                (min.min(point), max.max(point))
            });
        let viewport = Vec2::new(window.width(), window.height()).max(Vec2::ONE);
        let zoom = ((max - min + Vec2::splat(200.)) / (viewport * 0.72))
            .max_element()
            .clamp(1.05_f32.min(camera.max_zoom), camera.max_zoom);
        let inset = (viewport * zoom * 0.5).min(bounds.size() * 0.5);
        if !journey.busy() {
            camera.target = Some(((min + max) * 0.5).clamp(bounds.min + inset, bounds.max - inset));
            camera.zoom_target = Some(zoom);
        }
        let mut player = marker(
            "player".into(),
            "Gare Centrale".into(),
            at,
            MapRole::Player,
            MarkerPiece::Player,
            Color::srgb(0.94, 0.85, 0.49),
            false,
        );
        player.travels = true;
        if journey.busy() || !options.iter().any(|(_, stop)| art.at(*stop) == at) {
            places.push(player);
        }
    }
    overlay.clear_route();
    overlay.route_color = ROUTE_COLOR;
    for (index, stop) in options {
        overlay.extend_route(
            at,
            crate::terrain_view::walking_groups(
                &session.data.maps[0],
                &city.streets,
                current(&session),
                stop.map_node,
            ),
        );
        let piece = match stop.kind {
            Kind::Housing(_) => MarkerPiece::House,
            Kind::Study => MarkerPiece::Flag,
            Kind::Fight(Encounter::Boss) => MarkerPiece::HattedPawn,
            Kind::Fight(_) => MarkerPiece::SpikedPawn,
        };
        places.push(marker(
            index.to_string(),
            stop.name.into(),
            art.at(stop),
            MapRole::Selected,
            piece,
            ui::GOLD,
            true,
        ));
    }
    markers.font = fonts.bold.clone();
    markers.key = "route-city".into();
    markers.places = places;
    markers.revision += 1;
}

fn marker(
    id: String,
    name: String,
    position: Vec3,
    role: MapRole,
    piece: MarkerPiece,
    color: Color,
    show_label: bool,
) -> ScenePlace {
    ScenePlace {
        id,
        position,
        role,
        piece,
        fill: color,
        accent: Color::WHITE,
        travels: false,
        companion: None,
        labels: if show_label {
            vec![SceneLabel {
                key: "name".into(),
                text: name,
                size: 13.,
                color,
                role,
                offset: 19.,
            }]
        } else {
            Vec::new()
        },
    }
}

#[derive(Component)]
pub(super) struct Overview;

pub(super) fn setup_minimap(mut commands: Commands) {
    commands.spawn((
        Overview,
        ui::Panel,
        RelativeCursorPosition::default(),
        Visibility::Hidden,
        GlobalZIndex(3),
        Node {
            position_type: PositionType::Absolute,
            right: Val::Px(16.),
            bottom: Val::Px(22.),
            width: Val::Px(ht_map_view::MINI as f32),
            height: Val::Px(ht_map_view::MINI as f32),
            ..default()
        },
        ImageNode::default(),
    ));
}

pub(super) fn minimap(
    session: Res<Session>,
    playback: Res<crate::battle_feedback::BattlePlayback>,
    exploration: Res<ht_map_view::Exploration>,
    city: Res<CityView>,
    mut images: ResMut<Assets<Image>>,
    mut overview: Single<(&mut ImageNode, &mut Visibility), With<Overview>>,
    mut drawn: Local<Option<(u64, u64)>>,
) {
    use bevy::asset::RenderAssetUsages;
    use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
    let (node, visibility) = &mut *overview;
    let visible = !playback.busy()
        && !matches!(session.screen, Screen::Country)
        && !session
            .play()
            .is_some_and(|run| matches!(run.phase, Phase::Battle(_)));
    **visibility = if visible {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    };
    let key = (exploration.revision, city.revision);
    if !visible || *drawn == Some(key) {
        return;
    }
    let Some(mut map) = ht_map_view::MinimapImage::ground(&exploration, &city.minimap) else {
        return;
    };
    if let Some(player) = exploration.player {
        map.dot(map.projection.project(player), 3, [249, 203, 111, 255]);
    }
    if let Some(mut image) = images.get_mut(&node.image) {
        image.data = Some(map.pixels);
    } else {
        node.image = images.add(Image::new(
            Extent3d {
                width: ht_map_view::MINI as u32,
                height: ht_map_view::MINI as u32,
                depth_or_array_layers: 1,
            },
            TextureDimension::D2,
            map.pixels,
            TextureFormat::Rgba8UnormSrgb,
            RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
        ));
    }
    *drawn = Some(key);
}
