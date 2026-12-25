//! Start-up: camera, fonts, shared meshes, the hover tooltip.

use crate::prelude::*;

#[derive(Component)]
pub(crate) struct MapAttribution;

pub(crate) fn setup(mut commands: Commands, assets: Res<AssetServer>) {
    let fonts = Fonts {
        regular: assets.load("fonts/DejaVuSans.ttf"),
        bold: assets.load("fonts/DejaVuSans-Bold.ttf"),
    };
    commands.spawn((
        Text::new(""),
        MapAttribution,
        TranslatedText(msg("map-attribution")),
        TextFont::from_font_size(11.0).with_font(fonts.regular.clone()),
        TextColor(Color::srgb(0.9, 0.9, 0.9)),
        Node {
            position_type: PositionType::Absolute,
            left: Val::Px(12.0),
            top: Val::Px(TOP + 8.0),
            ..default()
        },
        GlobalZIndex(5),
        Pickable::IGNORE,
    ));
    // The hover tooltip lives outside the rebuilt UI so it can follow the mouse.
    commands.spawn((
        Tooltip,
        Node {
            position_type: PositionType::Absolute,
            width: Val::Px(240.),
            flex_direction: FlexDirection::Column,
            row_gap: Val::Px(8.),
            padding: UiRect::all(Val::Px(11.)),
            border: UiRect::all(Val::Px(2.)),
            border_radius: BorderRadius::all(Val::Px(8.)),
            ..default()
        },
        framed(),
        GlobalZIndex(100),
        Visibility::Hidden,
        Pickable::IGNORE,
    ));
    commands.insert_resource(fonts);
}
