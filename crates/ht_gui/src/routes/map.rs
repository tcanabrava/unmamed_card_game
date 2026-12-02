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
const NEXT: &str = "next";
const ROUTE_COLOR: Color = Color::srgb(0.27, 0.79, 0.73);
const BATTLE_COLOR: Color = Color::srgb(0.95, 0.43, 0.39);
const STUDY_COLOR: Color = Color::srgb(0.43, 0.73, 1.);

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
    panels: Query<&RelativeCursorPosition, With<ui::Panel>>,
    mut pointer: ResMut<MapPointer>,
    mut camera: ResMut<CameraControl>,
) {
    let open = matches!(session.screen, Screen::Choose { .. })
        || session
            .play()
            .is_some_and(|run| matches!(run.phase, Phase::Travel));
    pointer.enabled = open;
    pointer.over_ui = panels.iter().any(RelativeCursorPosition::cursor_over);
    camera.active = open;
    if !open || pointer.over_ui {
        camera.press = None;
    }
}

pub(super) fn click(
    mut session: ResMut<Session>,
    pointer: Res<MapPointer>,
    scene: Res<MapScene>,
    camera: Single<(&Camera, &GlobalTransform), With<CityCamera>>,
) {
    if let Some(position) = pointer.clicked
        && let Some(next) = scene.places.iter().find(|place| place.id == NEXT)
        && ht_map_view::marker_hit_rect(camera.0, camera.1, next.position, next.role, false)
            .is_some_and(|rect| rect.contains(position))
    {
        session.apply(Action::Advance);
    }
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
    mut frame: Local<Option<(&'static str, Option<usize>, u64)>>,
    mut overlay: ResMut<ht_map_view::RouteOverlay>,
    window: Single<&Window>,
) {
    let Some(bounds) = city.bounds else { return };
    let route = session.preview();
    let visited = session.play().map(|run| run.visited);
    let height = city.navigation_height.max(MAP_HEIGHT);
    let gare = art.anchors[GARE];
    let points: Vec<_> = std::iter::once(gare)
        .chain(
            route
                .into_iter()
                .flat_map(|route| route.stops.iter().map(|stop| art.at(*stop))),
        )
        .collect();
    let key = (route.map_or("", |route| route.name), visited, city.revision);
    if *frame == Some(key) {
        return;
    }
    overlay.clear_route();
    overlay.show_unexplored = true;
    overlay.route_color = ROUTE_COLOR;
    if let Some(route) = route {
        let map = &session.data.maps[0];
        let ids = std::iter::once(GARE)
            .chain(route.stops.iter().map(|stop| stop.map_node))
            .collect::<Vec<_>>();
        for (index, leg) in ids.windows(2).enumerate() {
            overlay.extend_route(
                points[index],
                crate::terrain_view::walking_groups(map, &city.streets, leg[0], leg[1]),
            );
        }
    }
    let old = frame.replace(key);
    camera.bounds = Some(bounds);
    camera.ground_height = height;
    camera.focus_height = points[visited.unwrap_or(0)].z;
    camera.max_zoom = 8.;
    if old.is_none_or(|old| (old.0, old.1) != (key.0, key.1)) {
        let distance = |points: &[Vec3]| {
            let min = points
                .iter()
                .map(|point| point.truncate())
                .reduce(Vec2::min)
                .unwrap_or(gare.truncate());
            let max = points
                .iter()
                .map(|point| point.truncate())
                .reduce(Vec2::max)
                .unwrap_or(gare.truncate());
            let space = Vec2::new(
                (window.width() - 355.).max(250.),
                (window.height() - 165.).max(240.),
            );
            let zoom = ((max - min + Vec2::splat(280.)) / space)
                .max_element()
                .clamp(0.95, 7.);
            ((min + max) * 0.5 + Vec2::X * (140. * zoom), zoom)
        };
        let view = if let Some(index) = visited {
            &points[index..(index + 2).min(points.len())]
        } else {
            points.as_slice()
        };
        let (target, zoom) = distance(view);
        if old.is_none() {
            camera.focus = target;
            camera.zoom = zoom;
        } else {
            camera.target = Some(target);
            camera.zoom_target = Some(zoom);
        }
    }

    let at = visited.map_or(gare, |index| points[index]);
    let mut places = vec![marker(
        "player".into(),
        "Gare Centrale".into(),
        at,
        MapRole::Player,
        MarkerPiece::Player,
        Color::srgb(0.94, 0.85, 0.49),
        visited.is_none_or(|index| index == 0),
    )];
    if let Some(route) = route {
        for (index, stop) in route.stops.iter().enumerate() {
            let is_next = visited == Some(index);
            let (piece, color) = match stop.kind {
                Kind::Housing(_) => (MarkerPiece::House, ROUTE_COLOR),
                Kind::Study => (MarkerPiece::Flag, STUDY_COLOR),
                Kind::Fight(Encounter::Boss) => (MarkerPiece::HattedPawn, BATTLE_COLOR),
                Kind::Fight(_) => (MarkerPiece::SpikedPawn, BATTLE_COLOR),
            };
            if visited == Some(index + 1) {
                continue;
            }
            places.push(marker(
                if is_next {
                    NEXT.into()
                } else {
                    format!("stop-{index}")
                },
                if is_next {
                    format!("{} · {}", index + 1, stop.name)
                } else {
                    format!("{}", index + 1)
                },
                points[index + 1],
                if is_next {
                    MapRole::Selected
                } else {
                    MapRole::Landmark
                },
                piece,
                if is_next { ui::GOLD } else { color },
                true,
            ));
        }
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
