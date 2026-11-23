//! Map viewer: the baked city alone, to judge lighting and ground detail.
//!
//! ```text
//! cargo run --release -p ht_gui --example map_viewer
//! cargo run --release -p ht_gui --example map_viewer -- --season winter --time dusk --zoom 0.4
//! cargo run --release -p ht_gui --example map_viewer -- --season autumn --screenshot /tmp/a.png
//! ```
//!
//! Keys: 1-4 summer/autumn/winter/spring, Tab next season, O ambient
//! occlusion, H shadows, F12 screenshot (`map-<season>-<n>.png` in the
//! current folder). Move with WASD/arrows or drag, zoom with the wheel or +/-.
//!
//! Shows the same city the game bakes (`build.rs` writes it into this
//! package's `OUT_DIR`), without fog, pieces or game rules.
use bevy::prelude::*;
use bevy::render::view::screenshot::{Screenshot, save_to_disk};
use ht_map_view::{CameraControl, CityCamera, CitySource, CityView, MAX_ZOOM, MIN_ZOOM, MapLighting, MapPointer, MapViewPlugin};
use ht_terrain::{Season, baked::map_fingerprint};
use std::borrow::Cow;

#[allow(dead_code)]
mod baked {
    include!(concat!(env!("OUT_DIR"), "/city_assets.rs"));
}

const SEASONS: [(Season, &str); 4] = [
    (Season::Summer, "summer"),
    (Season::Autumn, "autumn"),
    (Season::Winter, "winter"),
    (Season::Spring, "spring"),
];

#[derive(Clone, Copy)]
enum TimeOfDay {
    Dawn,
    Day,
    Dusk,
    Night,
}

impl TimeOfDay {
    fn name(self) -> &'static str {
        match self {
            Self::Dawn => "dawn",
            Self::Day => "day",
            Self::Dusk => "dusk",
            Self::Night => "night",
        }
    }

    fn lighting(self, season: Season) -> MapLighting {
        match self {
            Self::Dawn => MapLighting {
                sun_elevation: 8.,
                sun_azimuth: 100.,
                sun_color: Color::srgb(1., 0.77, 0.64),
                sun_illuminance: 3200.,
                sky_color: Color::srgb(0.73, 0.80, 1.),
                sky_brightness: 300.,
                city_lights: true,
                ..MapLighting::season(season)
            },
            Self::Day => MapLighting::season(season),
            Self::Dusk => MapLighting {
                sun_elevation: 5.,
                sun_azimuth: 250.,
                sun_color: Color::srgb(1., 0.57, 0.38),
                sun_illuminance: 1800.,
                sky_color: Color::srgb(0.73, 0.66, 1.),
                sky_brightness: 205.,
                city_lights: true,
                ..MapLighting::season(season)
            },
            Self::Night => MapLighting::night(season),
        }
    }
}

/// Frames to wait before `--screenshot`: shaders (SSAO, terrain) compile in
/// the background for the first few seconds.
const SCREENSHOT_FRAME: u32 = 360;

#[derive(Resource)]
struct Viewer {
    key: String,
    bytes: Cow<'static, [u8]>,
    season: usize,
    time: TimeOfDay,
    shots: u32,
    fitted: u64,
    zoom: f32,
    fit: bool,
    focus: Option<Vec2>,
    screenshot: Option<String>,
    frame: u32,
}

#[derive(Component)]
struct HelpText;

fn main() {
    let mut season = 0;
    let mut time = TimeOfDay::Day;
    let mut zoom: f32 = 1.0;
    let mut focus = None;
    let mut fit = false;
    let mut chapter = 0;
    let mut data_dir = None;
    let mut terrain = None;
    let mut screenshot = None;
    let mut shadows = true;
    let mut occlusion = true;
    let mut uncapped = false;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        let mut value = || args.next().unwrap_or_else(|| usage(&format!("{arg} needs a value")));
        match arg.as_str() {
            "--season" => {
                let name = value();
                season = SEASONS
                    .iter()
                    .position(|(_, id)| *id == name)
                    .unwrap_or_else(|| usage(&format!("unknown season {name}")));
            }
            "--focus" => {
                let coordinates = value();
                let (x, y) = coordinates.split_once(',').unwrap_or_else(|| usage("use --focus X,Y"));
                let coordinate = |part: &str| {
                    part.parse::<f32>().ok().filter(|v| v.is_finite())
                        .unwrap_or_else(|| usage("bad --focus coordinate"))
                };
                focus = Some(ht_map_view::world([coordinate(x), coordinate(y)]));
            }
            "--fit" => fit = true,
            "--zoom" => zoom = value().parse().unwrap_or_else(|_| usage("bad --zoom")),
            "--terrain" => terrain = Some(std::path::PathBuf::from(value())),
            "--data" => data_dir = Some(std::path::PathBuf::from(value())),
            "--chapter" => chapter = value().parse().unwrap_or_else(|_| usage("bad --chapter")),
            "--screenshot" => screenshot = Some(value()),
            "--time" => {
                time = match value().as_str() {
                    "dawn" => TimeOfDay::Dawn,
                    "day" => TimeOfDay::Day,
                    "dusk" => TimeOfDay::Dusk,
                    "night" => TimeOfDay::Night,
                    other => usage(&format!("unknown time {other}")),
                };
            }
            "--night" => time = TimeOfDay::Night,
            "--no-shadows" => shadows = false,
            "--no-occlusion" => occlusion = false,
            "--uncapped" => uncapped = true,
            "-h" | "--help" => usage(""),
            other => usage(&format!("unknown argument {other}")),
        }
    }
    let (key, bytes) = if let Some(path) = terrain {
        if data_dir.is_some() {
            usage("choose either --terrain or --data");
        }
        let real = ht_terrain::real::RealCity::load(&path)
            .unwrap_or_else(|error| usage(&format!("{}: {error}", path.display())));
        let start = std::time::Instant::now();
        let bytes = ht_terrain::baked::bake_geography(&real);
        eprintln!("Baked {} bytes in {:.2}s", bytes.len(), start.elapsed().as_secs_f32());
        (path.display().to_string(), Cow::Owned(bytes))
    } else {
        let assets = ht_core::assets::find_assets(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").as_path(),
        );
        let data_dir = data_dir.unwrap_or_else(|| assets.join("data"));
        let data = ht_core::GameData::load(data_dir).unwrap_or_else(|errors| {
            eprintln!("{}", errors.join("\n"));
            std::process::exit(1)
        });
        let map = data.maps.get(chapter)
            .unwrap_or_else(|| usage(&format!("there are {} chapters", data.maps.len())));
        let bytes = baked::city_bytes(map_fingerprint(map))
            .unwrap_or_else(|| usage(&format!("no baked city for map {}", map.id)));
        (map.id.clone(), Cow::Borrowed(bytes))
    };
    let fixed_fit = fit && screenshot.is_some();
    App::new()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "Map viewer".into(),
                // Without vsync the frame rate shows what a frame costs.
                present_mode: if uncapped {
                    bevy::window::PresentMode::AutoNoVsync
                } else {
                    bevy::window::PresentMode::AutoVsync
                },
                ..default()
            }),
            ..default()
        }))
        .add_plugins(MapViewPlugin)
        .insert_resource(CameraControl { active: !fixed_fit, ..default() })
        .insert_resource(MapPointer { enabled: !fixed_fit, ..default() })
        // Reactive like the game (20 fps while still), unless measuring.
        .insert_resource(if uncapped {
            bevy::winit::WinitSettings::continuous()
        } else {
            ht_map_view::pacing::reactive(20., 4.)
        })
        .add_plugins(bevy::diagnostic::FrameTimeDiagnosticsPlugin::default())
        .insert_resource(MapLighting {
            shadows,
            ambient_occlusion: occlusion,
            ..default()
        })
        .insert_resource(Viewer {
            key,
            bytes,
            season,
            time,
            shots: 0,
            fitted: 0,
            zoom: zoom.clamp(MIN_ZOOM, MAX_ZOOM),
            fit,
            focus,
            screenshot,
            frame: 0,
        })
        .add_systems(Startup, spawn_help)
        .add_systems(
            Update,
            (
                keys.before(ht_map_view::MapViewSystems::LoadCity),
                describe.before(ht_map_view::MapViewSystems::LoadCity),
                fit_camera
                    .after(ht_map_view::MapViewSystems::LoadCity)
                    .before(ht_map_view::MapViewSystems::DriveCamera),
                help,
                timed_screenshot,
                report_geometry.after(ht_map_view::MapViewSystems::LoadCity),
            ),
        )
        .run();
}

fn usage(error: &str) -> ! {
    if !error.is_empty() {
        eprintln!("{error}\n");
    }
    eprintln!(
        "map_viewer [--season summer|autumn|winter|spring] [--time dawn|day|dusk|night] [--zoom Z | --fit] [--focus X,Y] [--chapter N] [--data DIR | --terrain FILE]\n           [--no-shadows] [--no-occlusion] [--uncapped] [--screenshot FILE]"
    );
    std::process::exit(if error.is_empty() { 0 } else { 2 })
}

fn keys(
    keys: Res<ButtonInput<KeyCode>>,
    mut viewer: ResMut<Viewer>,
    mut lighting: ResMut<MapLighting>,
    mut cam: ResMut<CameraControl>,
    mut commands: Commands,
) {
    if viewer.fit && viewer.screenshot.is_some() {
        return;
    }
    let picks = [KeyCode::Digit1, KeyCode::Digit2, KeyCode::Digit3, KeyCode::Digit4];
    if let Some(i) = picks.iter().position(|k| keys.just_pressed(*k)) {
        viewer.season = i;
    }
    if keys.just_pressed(KeyCode::Tab) {
        viewer.season = (viewer.season + 1) % SEASONS.len();
    }
    if keys.just_pressed(KeyCode::KeyO) {
        lighting.ambient_occlusion = !lighting.ambient_occlusion;
    }
    if keys.just_pressed(KeyCode::KeyH) {
        lighting.shadows = !lighting.shadows;
    }
    for (key, factor) in [
        (KeyCode::Equal, 0.8),
        (KeyCode::NumpadAdd, 0.8),
        (KeyCode::Minus, 1.25),
        (KeyCode::NumpadSubtract, 1.25),
    ] {
        if keys.just_pressed(key) {
            let from = cam.zoom_target.unwrap_or(cam.zoom);
            cam.zoom_target = Some((from * factor).clamp(MIN_ZOOM, cam.max_zoom));
        }
    }
    if keys.just_pressed(KeyCode::F12) {
        viewer.shots += 1;
        let path = format!("map-{}-{}.png", SEASONS[viewer.season].1, viewer.shots);
        info!("saving {path}");
        commands.spawn(Screenshot::primary_window()).observe(save_to_disk(path));
    }
}

/// Tells the map which city and season to show, keeping the toggles.
fn describe(viewer: Res<Viewer>, mut city: ResMut<CityView>, mut lighting: ResMut<MapLighting>) {
    let season = SEASONS[viewer.season].0;
    if city.source.as_ref().is_some_and(|s| s.season == season) {
        return;
    }
    city.source = Some(CitySource {
        key: viewer.key.clone(),
        bytes: viewer.bytes.clone(),
        season,
    });
    *lighting = MapLighting {
        ambient_occlusion: lighting.ambient_occlusion,
        shadows: lighting.shadows,
        ..viewer.time.lighting(season)
    };
}

/// Centres the camera on a newly loaded city, once.
fn fit_camera(
    city: Res<CityView>,
    mut viewer: ResMut<Viewer>,
    mut cam: ResMut<CameraControl>,
    window: Single<&Window>,
    mut projection: Single<&mut Projection, With<CityCamera>>,
) {
    if viewer.fitted != 0 || city.revision == 0 {
        return;
    }
    let Some(bounds) = city.bounds else {
        return;
    };
    viewer.fitted = city.revision;
    cam.bounds = Some(bounds);
    cam.focus = viewer.focus.unwrap_or((bounds.min + bounds.max) * 0.5);
    cam.ground_height = city.navigation_height;
    cam.focus_height = city.navigation_height;
    if viewer.fit {
        let size = bounds.max - bounds.min;
        if let Projection::Perspective(perspective) = &mut **projection {
            let reference = (std::f32::consts::PI / 6.).tan();
            let actual = (perspective.fov * 0.5).tan();
            let fit = (size.x / window.width().max(1.)).max(size.y / window.height().max(1.));
            cam.zoom = (fit * 1.08 * reference / actual).max(1.5);
            cam.max_zoom = cam.max_zoom.max(cam.zoom);
            perspective.far = perspective.far.max(window.height() * cam.max_zoom / (2. * reference)
                + city.navigation_height.abs() + size.length());
        }
    } else {
        cam.zoom = viewer.zoom;
    }
}

/// Prints how much the city asks the GPU to draw, once per load.
fn report_geometry(
    city: Res<CityView>,
    meshes: Res<Assets<Mesh>>,
    drawn: Query<(&Mesh3d, Has<bevy::light::NotShadowCaster>), With<ht_map_view::CityTerrain>>,
    mut reported: Local<u64>,
) {
    if city.revision == *reported || drawn.is_empty() {
        return;
    }
    *reported = city.revision;
    let (mut draws, mut triangles, mut casters) = (0, 0, 0);
    for (mesh, no_shadow) in &drawn {
        let Some(mesh) = meshes.get(&mesh.0) else { continue };
        let count = mesh.indices().map_or(mesh.count_vertices(), |i| i.len()) / 3;
        draws += 1;
        triangles += count;
        if !no_shadow {
            casters += count;
        }
    }
    info!("city: {draws} meshes, {triangles} triangles, {casters} cast shadows");
}

fn spawn_help(mut commands: Commands) {
    commands.spawn((
        HelpText,
        Text::new(""),
        TextFont {
            font_size: FontSize::Px(15.0),
            ..default()
        },
        TextShadow::default(),
        Node {
            position_type: PositionType::Absolute,
            top: Val::Px(8.0),
            left: Val::Px(8.0),
            padding: UiRect::axes(Val::Px(8.0), Val::Px(5.0)),
            ..default()
        },
        BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.6)),
    ));
}

fn help(
    viewer: Res<Viewer>,
    lighting: Res<MapLighting>,
    cam: Res<CameraControl>,
    diagnostics: Res<bevy::diagnostic::DiagnosticsStore>,
    mut text: Single<&mut Text, With<HelpText>>,
) {
    let on = |b: bool| if b { "on" } else { "off" };
    let (fps, ms) = diagnostics
        .get(&bevy::diagnostic::FrameTimeDiagnosticsPlugin::FPS)
        .and_then(|d| d.smoothed())
        .map_or((0., 0.), |fps| (fps, 1000. / fps.max(0.001)));
    let line = format!(
        "{} / {}  |  {} {:.0} deg  |  zoom {:.2}  |  shadows {} (H)  |  occlusion {} (O)  |  {:.0} fps ({:.1} ms)\n\
         1-4 / Tab: season   WASD, drag: move   wheel, +/-: zoom   F12: screenshot",
        SEASONS[viewer.season].1,
        viewer.time.name(),
        if matches!(viewer.time, TimeOfDay::Night) { "moon" } else { "sun" },
        lighting.sun_elevation,
        cam.zoom,
        on(lighting.shadows),
        on(lighting.ambient_occlusion),
        fps,
        ms,
    );
    if text.0 != line {
        text.0 = line;
    }
}

/// `--screenshot FILE`: waits for shaders, saves, quits.
fn timed_screenshot(
    mut viewer: ResMut<Viewer>,
    mut commands: Commands,
    mut exit: MessageWriter<AppExit>,
    mut redraw: MessageWriter<bevy::window::RequestRedraw>,
) {
    let Some(path) = viewer.screenshot.clone() else {
        return;
    };
    // Full rate while waiting, not the idle tick.
    redraw.write(bevy::window::RequestRedraw);
    viewer.frame += 1;
    if viewer.frame == SCREENSHOT_FRAME {
        let _ = std::fs::remove_file(&path);
        commands.spawn(Screenshot::primary_window()).observe(save_to_disk(path.clone()));
    }
    if viewer.frame > SCREENSHOT_FRAME + 30 && std::path::Path::new(&path).exists() {
        exit.write(AppExit::Success);
    }
}
