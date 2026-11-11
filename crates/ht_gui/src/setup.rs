//! Start-up: camera, fonts, shared meshes, the hover tooltip.

use crate::prelude::*;

pub(crate) fn setup(
    mut commands: Commands,
    assets: Res<AssetServer>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    commands.spawn((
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
    let fonts = Fonts {
        regular: assets.load("fonts/DejaVuSans.ttf"),
        bold: assets.load("fonts/DejaVuSans-Bold.ttf"),
    };
    // The hover tooltip lives outside the rebuilt UI so it can follow the mouse.
    commands.spawn((
        Tooltip,
        Node {
            position_type: PositionType::Absolute,
            padding: UiRect::axes(Val::Px(8.0), Val::Px(5.0)),
            border_radius: BorderRadius::all(Val::Px(6.0)),
            ..default()
        },
        BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.85)),
        GlobalZIndex(100),
        Visibility::Hidden,
        Pickable::IGNORE,
        children![(
            Text::new(""),
            TextFont::from_font_size(14.0).with_font(fonts.bold.clone()),
            TextColor(TEXT),
            Pickable::IGNORE,
        )],
    ));
    commands.insert_resource(fonts);
    commands.insert_resource(MapAssets {
        circle: meshes.add(Circle::new(1.0)),
    });
}
