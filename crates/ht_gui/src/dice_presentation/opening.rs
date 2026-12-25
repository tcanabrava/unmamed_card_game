//! The opening D4 replaces the normal three actions for one turn.
use super::*;

pub(super) fn panel(root: &mut ChildSpawnerCommands, fonts: &Fonts, scene: &DiceScene, value: u32) {
    let (headline, accent) = match value {
        1 => ("battle-d4-rent", BAD_INK),
        2 => ("battle-d4-fee", BAD_INK),
        3 => ("battle-d4-even", GOLD_INK),
        _ => ("battle-d4-extra", GOOD_INK),
    };
    root.spawn((
        Node {
            width: Val::Px(290.),
            margin: UiRect::bottom(Val::VMin(12.)),
            padding: UiRect::vertical(Val::Px(12.)),
            border: UiRect::all(Val::Px(4.)),
            border_radius: BorderRadius::all(Val::Px(15.)),
            align_items: AlignItems::Center,
            flex_direction: FlexDirection::Column,
            ..default()
        },
        BorderColor::all(INK),
        BackgroundColor(CARD_FACE),
        BoxShadow::new(
            Color::srgba(0., 0., 0., 0.55),
            px(4.),
            px(7.),
            px(0.),
            px(5.),
        ),
    ))
    .with_children(|panel| {
        panel
            .spawn(Node {
                width: Val::Percent(100.),
                height: Val::Px(27.),
                ..default()
            })
            .with_children(|row| {
                row.spawn((DicePhase::Rolling, layer())).with_child(bold(
                    fonts,
                    msg("battle-d4-title"),
                    19.,
                    TAB,
                ));
                row.spawn((DicePhase::Result, Visibility::Hidden, layer()))
                    .with_child(bold(fonts, msg(headline), 21., accent));
            });
        panel.spawn((
            ImageNode::new(scene.image.clone()),
            Node {
                width: Val::VMin(22.),
                height: Val::VMin(22.),
                min_width: Val::Px(112.),
                min_height: Val::Px(112.),
                max_width: Val::Px(184.),
                max_height: Val::Px(184.),
                border_radius: BorderRadius::all(Val::Percent(50.)),
                ..default()
            },
            Pickable::IGNORE,
        ));
        panel
            .spawn(Node {
                width: Val::Percent(100.),
                height: Val::Px(72.),
                ..default()
            })
            .with_children(|row| {
                row.spawn((DicePhase::Rolling, layer()))
                    .with_children(|b| budget(b, fonts, None));
                row.spawn((DicePhase::Result, Visibility::Hidden, layer()))
                    .with_children(|b| budget(b, fonts, Some(value)));
            });
        panel
            .spawn((
                DiceAdvance,
                Node {
                    padding: UiRect::axes(Val::Px(24.), Val::Px(8.)),
                    border: UiRect::all(Val::Px(2.)),
                    border_radius: BorderRadius::all(Val::Px(8.)),
                    ..default()
                },
                BackgroundColor(GOLD),
                BorderColor::all(INK),
                Hoverable {
                    base: GOLD,
                    hover: Color::srgb(1., 0.92, 0.55),
                },
            ))
            .with_child((
                DiceAdvanceLabel,
                bold(fonts, msg("battle-d4-reveal"), 16., INK),
            ));
    });
}

fn layer() -> Node {
    Node {
        position_type: PositionType::Absolute,
        width: Val::Percent(100.),
        height: Val::Percent(100.),
        align_items: AlignItems::Center,
        justify_content: JustifyContent::Center,
        flex_direction: FlexDirection::Column,
        row_gap: Val::Px(9.),
        ..default()
    }
}

fn budget(parent: &mut ChildSpawnerCommands, fonts: &Fonts, face: Option<u32>) {
    parent
        .spawn(Node {
            column_gap: Val::Px(14.),
            ..default()
        })
        .with_children(|pips| {
            for slot in 1..=4 {
                let (fill, edge) = match (slot, face.unwrap_or(3)) {
                    (4, 4) => (GOOD_INK, INK),
                    (4, _) => (CARD_FACE, PENCIL),
                    (_, n) if slot > n => (CARD_FACE, BAD_INK),
                    _ => (GOLD, INK),
                };
                let mut pip = pips.spawn((
                    UiTransform::from_rotation(Rot2::degrees(45.)),
                    Node {
                        width: Val::Px(14.),
                        height: Val::Px(14.),
                        border: UiRect::all(Val::Px(2.)),
                        align_items: AlignItems::Center,
                        justify_content: JustifyContent::Center,
                        ..default()
                    },
                    BorderColor::all(edge),
                    BackgroundColor(fill),
                ));
                if slot <= 3 && face.is_some_and(|n| slot > n) {
                    pip.with_child((
                        Node {
                            width: Val::Px(22.),
                            height: Val::Px(2.),
                            flex_shrink: 0.,
                            ..default()
                        },
                        BackgroundColor(BAD_INK),
                    ));
                }
            }
        });
    let message = face.map_or_else(
        || msg("battle-d4-tumbling"),
        |v| msg("battle-d4-result").arg("count", v),
    );
    parent.spawn(bold(fonts, message, 22., INK));
}
