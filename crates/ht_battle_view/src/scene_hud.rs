//! Controls laid over the stage: a chip per fighter, a ticket that announces
//! the reply, the actions above the hand and the way on in the corner.
use super::*;

const HEALTH: [Color; 2] = [Color::srgb(0.16, 0.92, 0.83), Color::srgb(1., 0.33, 0.32)];
const EMPTY: Color = Color::srgb(0.24, 0.29, 0.37);

/// A loose rounded chip, the shape of everything that is not paper.
fn chip(node: Node, edge: Color) -> impl Bundle {
    (
        Node {
            border: UiRect::all(px(2)),
            border_radius: BorderRadius::all(px(17)),
            flex_shrink: 0.,
            ..node
        },
        BackgroundColor(CHIP),
        BorderColor::all(edge),
    )
}

/// Text as wide as its words, wrapped at `max_width` pixels.
fn words(parent: &mut ChildSpawnerCommands, dialog: &Dialog, value: &DialogText, max_width: f32) {
    parent.spawn((
        Text::new(value.text.clone()),
        TextFont::from_font_size(value.size).with_font(if value.bold {
            dialog.bold.clone()
        } else {
            dialog.regular.clone()
        }),
        TextColor(value.color),
        TextLayout::new(Justify::Center, bevy::text::LineBreak::WordBoundary),
        Node {
            max_width: px(max_width.max(1.)),
            flex_shrink: 0.,
            ..default()
        },
        Pickable::IGNORE,
    ));
}

pub(super) fn render(commands: &mut Commands, dialog: &Dialog, assets: Option<&AssetServer>) {
    commands
        .spawn((
            BattleDialogRoot,
            Pickable::IGNORE,
            GlobalZIndex(9),
            Node {
                position_type: PositionType::Absolute,
                left: px(dialog.left),
                top: px(dialog.top),
                width: px(dialog.width),
                height: px(dialog.max_height),
                ..default()
            },
        ))
        .with_children(|root| {
            if let Some(other) = dialog.scene.as_ref().and_then(|hud| hud.companion.as_ref()) {
                companion(root, dialog, other);
            }
            fighter(root, dialog, 0, &dialog.details);
            fighter(root, dialog, 1, &dialog.heading);
            ticket(root, dialog);
            if let Some(hud) = &dialog.scene {
                if let Some(caption) = &hud.caption {
                    self::caption(root, dialog, caption);
                }
                budget(root, dialog, hud, assets);
            }
            corner(root, dialog, assets);
        });
}

fn fighter(root: &mut ChildSpawnerCommands, dialog: &Dialog, index: usize, values: &[DialogText]) {
    let width = (dialog.width * 0.27).clamp(90., 380.);
    let edge = if index == 0 {
        AlignItems::Start
    } else {
        AlignItems::End
    };
    root.spawn((
        Node {
            position_type: PositionType::Absolute,
            left: if index == 0 { px(0) } else { Val::Auto },
            right: if index == 0 { Val::Auto } else { px(0) },
            width: px(width),
            flex_direction: FlexDirection::Column,
            align_items: edge,
            row_gap: px(5),
            ..default()
        },
        Pickable::IGNORE,
    ))
    .with_children(|side| {
        side.spawn((
            BattleUiBlocker,
            chip(
                Node {
                    width: percent(100),
                    flex_direction: FlexDirection::Column,
                    align_items: edge,
                    row_gap: px(4),
                    padding: UiRect::new(px(14), px(14), px(4), px(7)),
                    ..default()
                },
                EDGE,
            ),
        ))
        .with_children(|health| {
            if let Some(name) = values.first() {
                words(health, dialog, name, width - 32.);
            }
            if let Some(meters) = dialog.meters {
                let loss = dialog
                    .scene
                    .as_ref()
                    .map_or(0., |h| h.projected_loss[index]);
                meter(health, dialog, index, meters[index], loss, width - 32.);
            }
        });
        // Effects are small notes under the name, so the picture shows between.
        for value in values.iter().skip(1) {
            side.spawn((
                BattleUiBlocker,
                chip(
                    Node {
                        padding: UiRect::axes(px(11), px(3)),
                        max_width: percent(100),
                        ..default()
                    },
                    EDGE,
                ),
            ))
            .with_children(|note| words(note, dialog, value, width - 26.));
        }
    });
}

/// A plate at the feet, inside an invisible button around the figure.
fn companion(root: &mut ChildSpawnerCommands, dialog: &Dialog, other: &Companion) {
    let width = (dialog.width * 0.17).clamp(120., 230.);
    let mut figure = root.spawn((
        Hovered::default(),
        Node {
            position_type: PositionType::Absolute,
            left: px(other.figure.center().x - dialog.left - width / 2.),
            top: px(other.figure.min.y - dialog.top),
            width: px(width),
            height: px(other.figure.height()),
            flex_direction: FlexDirection::Column,
            justify_content: JustifyContent::End,
            ..default()
        },
        BackgroundColor(Color::NONE),
    ));
    match &other.control {
        Some(control) => figure.insert((
            BattleUiBlocker,
            Control {
                revision: dialog.revision,
                action: control.action,
                enabled: control.enabled,
                primary: false,
                danger: false,
                figure: true,
            },
        )),
        None => figure.insert(Pickable::IGNORE),
    };
    figure.with_children(|figure| {
        figure
            .spawn((
                chip(
                    Node {
                        width: percent(100),
                        flex_direction: FlexDirection::Column,
                        align_items: AlignItems::Center,
                        row_gap: px(3),
                        padding: UiRect::new(px(10), px(10), px(3), px(6)),
                        ..default()
                    },
                    if other.control.is_some() { dialog.accent } else { EDGE },
                ),
                Pickable::IGNORE,
            ))
            .with_children(|plate| {
                words(plate, dialog, &other.name, width - 24.);
                meter(plate, dialog, 1, other.life, 0., width - 24.);
                if let Some(note) = &other.note {
                    words(plate, dialog, note, width - 24.);
                }
                if let Some(control) = &other.control {
                    let key = control.key.as_deref().unwrap_or_default();
                    let hint = DialogText {
                        text: format!("{}  {key}", control.label),
                        size: 13.,
                        color: Color::WHITE,
                        bold: true,
                    };
                    words(plate, dialog, &hint, width - 24.);
                }
            });
    });
}

fn meter(
    parent: &mut ChildSpawnerCommands,
    dialog: &Dialog,
    index: usize,
    life: f32,
    loss: f32,
    width: f32,
) {
    let life = life.clamp(0., 1.);
    let loss = loss.clamp(0., life);
    parent
        .spawn((
            Node {
                height: px(9),
                width: percent(100),
                // Keep solid HP anchored to the outside of either bar.
                flex_direction: if index == 0 {
                    FlexDirection::Row
                } else {
                    FlexDirection::RowReverse
                },
                border_radius: BorderRadius::all(px(4)),
                overflow: Overflow::clip(),
                ..default()
            },
            BackgroundColor(EMPTY),
            Pickable::IGNORE,
        ))
        .with_children(|bar| {
            bar.spawn((
                Node {
                    width: percent(100. * (life - loss)),
                    height: percent(100),
                    ..default()
                },
                BackgroundColor(HEALTH[index]),
                Pickable::IGNORE,
            ));
            if loss <= 0. {
                return;
            }
            bar.spawn((
                Node {
                    width: percent(100. * loss),
                    height: percent(100),
                    overflow: Overflow::clip(),
                    ..default()
                },
                BackgroundColor(Color::srgb(0.52, 0.19, 0.27)),
                Pickable::IGNORE,
            ))
            .with_children(|stripes| {
                for _ in 0..(width * loss / 10.).ceil() as usize + 1 {
                    stripes.spawn((
                        Node {
                            width: px(5),
                            height: px(18),
                            margin: UiRect::right(px(5)),
                            flex_shrink: 0.,
                            ..default()
                        },
                        UiTransform::from_rotation(Rot2::degrees(25.)),
                        BackgroundColor(if index == 0 {
                            Color::srgb(1., 0.52, 0.41)
                        } else {
                            dialog.accent
                        }),
                        Pickable::IGNORE,
                    ));
                }
            });
        });
}

/// What the opponent does next, on paper between the two fighters.
fn ticket(root: &mut ChildSpawnerCommands, dialog: &Dialog) {
    if dialog.intent.is_empty() {
        return;
    }
    let width = (dialog.width * 0.40).min(560.);
    let paper = dialog.scene.as_ref().map_or(CHIP, |hud| hud.paper);
    root.spawn((
        Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            justify_content: JustifyContent::Center,
            ..default()
        },
        Pickable::IGNORE,
    ))
    .with_children(|row| {
        row.spawn((
            BattleUiBlocker,
            Hovered::default(),
            Node {
                // A preview must not make the ticket jump about.
                min_width: px(width * 0.62),
                max_width: px(width),
                padding: UiRect::axes(px(16), px(6)),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                row_gap: px(3),
                border: UiRect::all(px(3)),
                border_radius: BorderRadius::all(px(8)),
                ..default()
            },
            BackgroundColor(paper),
            BorderColor::all(EDGE),
            BoxShadow::new(
                Color::srgba(0.02, 0.01, 0.08, 0.5),
                px(3),
                px(5),
                px(0),
                px(4),
            ),
        ))
        .with_children(|ticket| {
            for value in &dialog.intent {
                words(ticket, dialog, value, width - 38.);
            }
            if dialog.footer.is_empty() {
                return;
            }
            ticket
                .spawn((
                    HoverDetails,
                    Node {
                        display: Display::None,
                        flex_direction: FlexDirection::Column,
                        align_items: AlignItems::Center,
                        row_gap: px(4),
                        ..default()
                    },
                    Pickable::IGNORE,
                ))
                .with_children(|list| {
                    for value in &dialog.footer {
                        words(list, dialog, value, width - 38.);
                    }
                });
        });
    });
}

fn caption(root: &mut ChildSpawnerCommands, dialog: &Dialog, value: &DialogText) {
    root.spawn((
        Node {
            position_type: PositionType::Absolute,
            top: percent(25),
            width: percent(100),
            justify_content: JustifyContent::Center,
            ..default()
        },
        Pickable::IGNORE,
    ))
    .with_children(|row| {
        row.spawn((
            chip(
                Node {
                    padding: UiRect::axes(px(18), px(6)),
                    ..default()
                },
                EDGE,
            ),
            Pickable::IGNORE,
        ))
        .with_children(|label| words(label, dialog, value, dialog.width * 0.5));
    });
}

/// The actions left and whatever spends or replaces them.
fn budget(
    root: &mut ChildSpawnerCommands,
    dialog: &Dialog,
    hud: &SceneHud,
    assets: Option<&AssetServer>,
) {
    root.spawn((
        Node {
            position_type: PositionType::Absolute,
            // A lifted card must not touch this row.
            bottom: px(14),
            width: percent(100),
            column_gap: px(8),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..default()
        },
        Pickable::IGNORE,
    ))
    .with_children(|row| {
        row.spawn((
            chip(
                Node {
                    min_height: px(36),
                    column_gap: px(6),
                    align_items: AlignItems::Center,
                    padding: UiRect::axes(px(14), px(4)),
                    ..default()
                },
                EDGE,
            ),
            Pickable::IGNORE,
        ))
        .with_children(|bar| {
            for i in 0..if hud.pips { hud.actions.max(3) } else { 0 } {
                bar.spawn((
                    Node {
                        width: px(11),
                        height: px(11),
                        margin: UiRect::all(px(2)),
                        ..default()
                    },
                    BackgroundColor(if i < hud.actions {
                        dialog.accent
                    } else {
                        EMPTY
                    }),
                    UiTransform::from_rotation(Rot2::degrees(45.)),
                    Pickable::IGNORE,
                ));
            }
            words(
                bar,
                dialog,
                &DialogText {
                    text: hud.budget.clone(),
                    size: 15.,
                    color: Color::WHITE,
                    bold: true,
                },
                dialog.width * 0.7,
            );
        });
        for control in &dialog.controls {
            if control.place == ControlPlace::Hand {
                button(row, dialog, control, assets);
            }
        }
    });
}

fn corner(root: &mut ChildSpawnerCommands, dialog: &Dialog, assets: Option<&AssetServer>) {
    // Without scene data every control belongs here, inside the dialog.
    let end = dialog.scene.as_ref().map_or(
        Vec2::new(dialog.left + dialog.width, dialog.top + dialog.max_height),
        |hud| hud.corner,
    );
    let primary = dialog.scene.as_ref().and_then(|hud| hud.primary);
    root.spawn((
        Node {
            position_type: PositionType::Absolute,
            right: px(dialog.left + dialog.width - end.x),
            bottom: px(dialog.top + dialog.max_height - end.y),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::End,
            row_gap: px(9),
            ..default()
        },
        Pickable::IGNORE,
    ))
    .with_children(|stack| {
        let mut controls: Vec<_> = dialog
            .controls
            .iter()
            .filter(|c| dialog.scene.is_none() || c.place == ControlPlace::Corner)
            .collect();
        controls.sort_by_key(|c| primary == Some(c.action));
        for control in controls {
            button(stack, dialog, control, assets);
        }
    });
}

fn button(
    parent: &mut ChildSpawnerCommands,
    dialog: &Dialog,
    control: &DialogControl,
    assets: Option<&AssetServer>,
) {
    let primary = dialog.scene.as_ref().and_then(|hud| hud.primary) == Some(control.action);
    let danger = primary && dialog.scene.as_ref().is_some_and(|hud| hud.danger);
    let mut button = parent.spawn((
        Control {
            revision: dialog.revision,
            action: control.action,
            enabled: control.enabled,
            primary,
            danger,
            figure: false,
        },
        BattleUiBlocker,
        Hovered::default(),
        Node {
            min_height: px(if primary { 50 } else { 36 }),
            // The picture is spawned after the label but stands before it.
            flex_direction: FlexDirection::RowReverse,
            align_items: AlignItems::Center,
            column_gap: px(7),
            padding: if primary {
                UiRect::axes(px(16), px(10))
            } else {
                UiRect::axes(px(14), px(7))
            },
            border: UiRect::all(px(2)),
            border_radius: BorderRadius::all(px(if primary { 8 } else { 18 })),
            flex_shrink: 0.,
            ..default()
        },
        BackgroundColor(CHIP),
        BorderColor::all(if control.place == ControlPlace::Hand {
            dialog.accent
        } else {
            EDGE
        }),
    ));
    if primary {
        button.insert(BoxShadow::new(
            Color::srgba(0., 0., 0., 0.55),
            px(0),
            px(4),
            px(0),
            px(0),
        ));
    }
    button.with_children(|button| {
        if let Some(key) = &control.key {
            let shade = if primary && !danger {
                EDGE
            } else {
                Color::WHITE
            };
            words(
                button,
                dialog,
                &DialogText {
                    text: key.clone(),
                    size: 12.,
                    color: shade,
                    bold: false,
                },
                60.,
            );
        }
        words(
            button,
            dialog,
            &DialogText {
                text: control.label.clone(),
                size: if primary { 19. } else { 15. },
                color: match (control.enabled, primary) {
                    (false, _) => Color::srgb(0.5, 0.5, 0.5),
                    (_, true) if !danger => EDGE,
                    _ => Color::WHITE,
                },
                bold: true,
            },
            dialog.width * 0.6 - 60.,
        );
        if let (Some(icon), Some(assets)) = (&control.icon, assets) {
            button.spawn((
                ImageNode::new(assets.load(icon.clone())),
                Node {
                    width: px(22),
                    height: px(22),
                    flex_shrink: 0.,
                    ..default()
                },
                Pickable::IGNORE,
            ));
        }
        if let Some(hint) = &control.hint {
            button
                .spawn((
                    HoverDetails,
                    Node {
                        display: Display::None,
                        position_type: PositionType::Absolute,
                        right: px(0),
                        bottom: percent(120),
                        width: px(300),
                        padding: UiRect::axes(px(14), px(9)),
                        border: UiRect::all(px(2)),
                        border_radius: BorderRadius::all(px(8)),
                        ..default()
                    },
                    BackgroundColor(CHIP),
                    BorderColor::all(EDGE),
                    Pickable::IGNORE,
                ))
                .with_child((
                    Text::new(hint.clone()),
                    TextFont::from_font_size(14.).with_font(dialog.bold.clone()),
                    TextColor(Color::WHITE),
                    Pickable::IGNORE,
                ));
        }
    });
}
