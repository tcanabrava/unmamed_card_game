//! City rendering, navigation, exploration and map input.
use crate::prelude::*;
/// Installs the game's 3D map feature. The host provides the current game and camera state.
pub struct CityMapPlugin;
impl Plugin for CityMapPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(MaterialPlugin::<ht_map_view::water::WaterMaterial>::default())
            .init_resource::<MapEntityCache>()
            .init_resource::<MapScene>()
            .init_resource::<MapLabelTexts>()
            .init_resource::<LabelObstacles>()
            .init_resource::<TravelMotion>()
            .init_resource::<FogView>()
            .init_resource::<NavigationView>()
            .init_resource::<Weather>()
            .init_resource::<TerrainCache>()
            .init_resource::<CityView>()
            .add_systems(Startup, (setup_city_camera, setup_markers))
            .add_systems(
                Update,
                (
                    update_terrain,
                    ht_map_view::update_city,
                    sync_terrain,
                    update_travel_motion,
                    handle_minimap.run_if(run_active),
                    handle_map_mouse.run_if(run_active),
                    update_exploration,
                    ht_map_view::glide_zoom,
                    camera_control,
                    ht_map_view::drive_camera,
                    update_fog,
                    rebuild_map,
                    sync_map_scene,
                    decorate_map_labels,
                )
                    .chain()
                    .in_set(UiStage::Map),
            )
            .add_systems(
                Update,
                (
                    update_tooltip,
                    update_street_preview,
                    animate_route_buildings,
                    draw_destination_building,
                    draw_boarding_stops,
                    crate::route_arcs::draw_selected_route,
                    describe_weather,
                    draw_weather,
                    update_navigation,
                    animate_player,
                )
                    .chain()
                    .in_set(UiStage::MapOverlays),
            )
            .add_systems(
                PostUpdate,
                (position_moving_player, size_markers)
                    .chain()
                    .after(bevy::camera::CameraUpdateSystems)
                    .before(bevy::transform::TransformSystems::Propagate)
                    .before(bevy::camera::visibility::VisibilitySystems::VisibilityPropagate),
            )
            .add_systems(
                PostUpdate,
                (position_player_indicator, describe_label_obstacles, project_map_labels)
                    .chain()
                    .after(bevy::transform::TransformSystems::Propagate)
                    .after(bevy::camera::CameraUpdateSystems)
                    .before(bevy::ui::UiSystems::Layout),
            );
    }
}
