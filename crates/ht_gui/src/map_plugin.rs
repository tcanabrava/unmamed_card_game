//! City rendering, navigation, exploration and map input.
use crate::prelude::*;
use ht_map_view::MapViewSystems as View;
/// Installs the game's 3D map: `ht_map_view` draws, these systems describe
/// the current game to it and handle this game's map input and guidance.
pub struct CityMapPlugin;
impl Plugin for CityMapPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(ht_map_view::MapViewPlugin)
            .init_resource::<MapLabelTexts>()
            .init_resource::<NavigationView>()
            .init_resource::<TerrainCache>()
            .configure_sets(
                Update,
                (
                    (
                        View::LoadCity,
                        View::Pointer,
                        View::GlideZoom,
                        View::DriveCamera,
                        View::Fog,
                        View::Scene,
                    )
                        .in_set(UiStage::Map),
                    View::Overlays.in_set(UiStage::MapOverlays),
                ),
            )
            .add_systems(
                Update,
                (
                    update_terrain.before(View::LoadCity),
                    (
                        sync_terrain,
                        update_travel_motion,
                        handle_minimap.run_if(run_active),
                        describe_map_pointer.run_if(run_active),
                        disable_map_pointer.run_if(not(run_active)),
                    )
                        .chain()
                        .after(View::LoadCity)
                        .before(View::Pointer),
                    (handle_map_click, update_exploration)
                        .chain()
                        .after(View::Pointer)
                        .before(View::GlideZoom),
                    camera_control
                        .after(View::GlideZoom)
                        .before(View::DriveCamera),
                    rebuild_map.after(View::Fog).before(View::Scene),
                    decorate_map_labels.after(View::Scene),
                )
                    .in_set(UiStage::Map),
            )
            .add_systems(
                Update,
                (
                    (
                        update_tooltip,
                        update_street_preview,
                        crate::route_arcs::describe_route_overlay,
                        describe_weather,
                    )
                        .chain()
                        .before(View::Overlays),
                    (
                        update_navigation,
                        animate_player,
                    )
                        .chain()
                        .after(View::Overlays),
                )
                    .in_set(UiStage::MapOverlays),
            )
            .add_systems(
                PostUpdate,
                describe_label_obstacles
                    .after(bevy::transform::TransformSystems::Propagate)
                    .after(bevy::camera::CameraUpdateSystems)
                    .before(View::Labels),
            );
    }
}
