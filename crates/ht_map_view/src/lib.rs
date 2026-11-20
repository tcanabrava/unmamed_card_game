//! A 3D city map for Bevy.
//!
//! Knows nothing about any particular game: the host describes what is on
//! the map (which places, which pieces, what the labels say) and this crate
//! draws it.
//!
//! Add [`MapViewPlugin`], then each frame fill what you want shown:
//! `CityView::source` (which baked city), `MapScene` (the places),
//! `CameraControl` (what to look at), `MapPointer` (may the mouse move it), `Exploration::reveal` (what was seen),
//! `TravelMotion` (a moving piece), `RouteOverlay`, `Weather::style`, `MapLighting` and `LabelObstacles`.
//! Order your systems around [`MapViewSystems`].
//!
//! - [`layout`]: what each kind of map item is allowed to show at a zoom
//!   level (`MapRole`) and collision-free screen placement of labels.
//! - [`markers`]: 3D board pieces (`MarkerPiece`, `MarkerAssets`) with
//!   [`marker_icons`] sign faces and the [`marker_mesh`] house roof.
//! - [`camera`]: the tilting city camera (`CameraControl`), driven by what
//!   the host asks it to look at, and screen-constant marker sizing.
//! - [`city`]: a baked `ht_terrain` city uploaded as ground, water and
//!   building meshes (`CityView`).
//! - [`exploration`]: what the player has seen (`Exploration`), the fog
//!   plane over the rest, and its save format.
//! - [`renderer::BuildingClearance`]: vertex-coloured city meshes whose buildings fade
//!   smoothly out of the way of a route.
//! - [`scene`]: the places the host describes (`MapScene`), kept as
//!   retained entities, and their labels laid out on screen.
//! - [`minimap`]: an overview image of the explored ground that the host
//!   marks up (`MinimapImage`).
//! - [`pacing`]: reactive frame rate (`reactive`, `keep_map_awake`).
//! - [`pointer`]: wheel zoom, drag pan and bare-map clicks (`MapPointer`).
//! - [`route_overlay`]: dots flowing along a route, building outlines and
//!   pins (`RouteOverlay`).
//! - [`travel`]: a piece hopping along a street path (`TravelMotion`).
//! - [`weather`]: falling particles in a host-chosen style.
//! - [`lighting`]: the sun, sky light and shadows (`MapLighting`).
//! - [`terrain`]: ground detail (noise and bumps per surface type).
//! - [`water`]: the animated water material.

pub mod bounds;
pub mod camera;
pub mod exploration;
pub mod layout;
pub mod marker_icons;
pub mod marker_mesh;
pub mod markers;
pub mod minimap;
pub mod pacing;
pub mod pointer;
pub mod renderer;
pub mod route_overlay;
pub mod scene;
pub mod travel;
pub mod weather;

pub use bounds::*;
pub use camera::*;
pub use city::*;
pub use exploration::*;
pub use layout::*;
pub use lighting::*;
pub use markers::*;
pub use minimap::*;
pub use pointer::*;
pub use renderer::{BuildingClearance, city, lighting, terrain, water};
pub use route_overlay::*;
pub use scene::*;
pub use travel::*;
pub use weather::*;

/// Navigation overlays sit above the tallest generated tower.
pub const MAP_HEIGHT: f32 = 130.0;

/// Closest zoom (1 = one map unit per screen pixel; bigger = further away).
pub const MIN_ZOOM: f32 = 0.35;

/// Furthest zoom.
pub const MAX_ZOOM: f32 = 3.5;

/// Street names are only shown when zoomed in closer than this.
pub const STREET_LABEL_ZOOM: f32 = 0.85;

use bevy::prelude::*;

/// The crate's systems, in the order they run. Describe the map before the
/// step that reads your description.
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MapViewSystems {
    /// `Update`: loads `CityView::source` when it changes.
    LoadCity,
    /// `Update`: wheel zoom, drag pan, and `MapPointer::clicked`.
    Pointer,
    /// `Update`: glides the zoom towards the wheel target.
    GlideZoom,
    /// `Update`: moves the camera to what `CameraControl` asks for.
    DriveCamera,
    /// `Update`: refreshes the fog from `Exploration`.
    Fog,
    /// `Update`: spawns and retains what `MapScene` describes.
    Scene,
    /// `Update`: building fades, weather and lighting, not ordered against the rest.
    Overlays,
    /// `PostUpdate`: moves the travelling piece and sizes the markers.
    Markers,
    /// `PostUpdate`: lays the labels out around `LabelObstacles`.
    Labels,
}

/// The whole map: camera, city, fog, places, labels, weather.
pub struct MapViewPlugin;

impl Plugin for MapViewPlugin {
    fn build(&self, app: &mut App) {
        use MapViewSystems::*;
        use renderer::{
            animate_route_buildings, apply_lighting, fit_shadows_to_zoom, prepare_windows,
            setup_sun, update_city, update_window_visibility,
        };
        renderer::register_materials(app);
        app.init_resource::<CameraControl>()
            .init_resource::<CityView>()
            .init_resource::<Exploration>()
            .init_resource::<FogView>()
            .init_resource::<MapEntityCache>()
            .init_resource::<MarkerSymbols>()
            .init_resource::<MapScene>()
            .init_resource::<MapPointer>()
            .init_resource::<RouteOverlay>()
            .init_resource::<LabelObstacles>()
            .init_resource::<TravelMotion>()
            .init_resource::<Weather>()
            .init_resource::<MapLighting>()
            .add_systems(Startup, (setup_city_camera, setup_sun, setup_markers))
            .configure_sets(
                Update,
                (LoadCity, Pointer, GlideZoom, DriveCamera, Fog, Scene).chain(),
            )
            .add_systems(
                Update,
                (
                    update_city.in_set(LoadCity),
                    handle_map_pointer.in_set(Pointer),
                    glide_zoom.in_set(GlideZoom),
                    drive_camera.in_set(DriveCamera),
                    (update_fog, cull_fogged_stands).chain().in_set(Fog),
                    sync_map_scene.in_set(Scene),
                    (
                        animate_route_buildings,
                        draw_route_overlay,
                        draw_weather,
                        apply_lighting,
                        (prepare_windows, update_window_visibility)
                            .chain()
                            .after(LoadCity),
                        fit_shadows_to_zoom,
                    )
                        .in_set(Overlays),
                ),
            )
            .add_systems(
                PostUpdate,
                (position_moving_player, size_markers)
                    .chain()
                    .in_set(Markers)
                    .after(bevy::camera::CameraUpdateSystems)
                    .before(bevy::transform::TransformSystems::Propagate)
                    .before(bevy::camera::visibility::VisibilitySystems::VisibilityPropagate),
            )
            .add_systems(Last, pacing::keep_map_awake)
            .add_systems(
                PostUpdate,
                project_map_labels
                    .in_set(Labels)
                    .after(bevy::transform::TransformSystems::Propagate)
                    .after(bevy::camera::CameraUpdateSystems)
                    .before(bevy::ui::UiSystems::Layout),
            );
    }
}
