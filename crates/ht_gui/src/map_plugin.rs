//! City rendering, navigation, exploration and map input.
use crate::prelude::*;
/// Installs the game's 3D map feature. The host provides the current game and camera state.
pub struct CityMapPlugin;
#[derive(Component)]
pub(crate) struct CityCamera;
impl Plugin for CityMapPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(MaterialPlugin::<ht_map_view::water::WaterMaterial>::default())
            .init_resource::<MapEntityCache>()
            .init_resource::<TravelMotion>()
            .init_resource::<FogView>()
            .init_resource::<NavigationView>()
            .init_resource::<Weather>()
            .init_resource::<TerrainCache>()
            .add_systems(Startup, (setup_city_camera, setup_markers))
            .add_systems(
                Update,
                (
                    update_terrain,
                    update_travel_motion,
                    handle_minimap.run_if(run_active),
                    handle_map_mouse.run_if(run_active),
                    update_exploration,
                    camera_control,
                    update_fog,
                    rebuild_map,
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
                (position_player_indicator, project_map_labels)
                    .chain()
                    .after(bevy::transform::TransformSystems::Propagate)
                    .after(bevy::camera::CameraUpdateSystems)
                    .before(bevy::ui::UiSystems::Layout),
            );
    }
}
fn setup_city_camera(mut commands: Commands) {
    commands.spawn((
        CityCamera,
        IsDefaultUiCamera,
        Camera3d::default(),
        Msaa::Sample4,
        bevy::anti_alias::fxaa::Fxaa::default(),
        Transform::from_xyz(0.0, 0.0, 1500.0),
    ));
    commands.spawn((
        DirectionalLight {
            illuminance: 12000.0,
            ..default()
        },
        Transform::from_rotation(Quat::from_euler(EulerRot::XYZ, -0.45, -0.35, 0.0)),
    ));
}
