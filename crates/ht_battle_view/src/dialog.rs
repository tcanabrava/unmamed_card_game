//! Battle controls supplied as presentation data. Hosts translate text and apply actions.
use bevy::picking::{
    hover::Hovered,
    prelude::{PointerButton, PointerPress},
};
use bevy::prelude::*;

#[derive(Resource, Default)]
pub struct BattleDialog(pub Option<Dialog>);
#[derive(Clone, PartialEq)]
pub struct Dialog {
    /// Host token used to reject input from an obsolete fight/selection.
    pub revision: u64,
    pub in_scene: bool,
    /// Remaining fractions for the left and right fighters.
    pub meters: Option<[f32; 2]>,
    pub scene: Option<SceneHud>,
    pub left: f32,
    pub top: f32,
    pub width: f32,
    pub max_height: f32,
    pub regular: Handle<Font>,
    pub bold: Handle<Font>,
    pub accent: Color,
    pub heading: Vec<DialogText>,
    pub intent: Vec<DialogText>,
    pub details: Vec<DialogText>,
    pub controls: Vec<DialogControl>,
    pub footer: Vec<DialogText>,
}
#[derive(Clone, PartialEq)]
pub struct SceneHud {
    /// Fractions of the two maximum HP totals at risk in the preview.
    pub projected_loss: [f32; 2],
    /// Student shield immediately after the inspected card, before the reply.
    pub projected_shield: Option<i32>,
    pub actions: u32,
    pub budget: String,
    pub primary: Option<u32>,
    pub caption: Option<DialogText>,
}
#[derive(Component)]
struct HoverDetails;
fn inspect_plan(
    keys: Option<Res<ButtonInput<KeyCode>>>,
    panels: Query<&Hovered>,
    mut details: Query<(&ChildOf, &mut Node), With<HoverDetails>>,
) {
    for (parent, mut node) in &mut details {
        node.display = if keys.as_ref().is_some_and(|keys| keys.pressed(KeyCode::F1))
            || panels.get(parent.parent()).is_ok_and(|hover| hover.get())
        {
            Display::Flex
        } else {
            Display::None
        };
    }
}

#[derive(Clone, PartialEq)]
pub struct DialogText {
    pub text: String,
    pub size: f32,
    pub color: Color,
    pub bold: bool,
}
#[derive(Clone, PartialEq)]
pub struct DialogControl {
    /// Optional scene tooltip shown on hover or while holding F1.
    pub hint: Option<String>,
    pub action: u32,
    pub label: String,
    pub enabled: bool,
}
#[derive(Message, Debug, Clone, Copy)]
pub struct BattleAction {
    pub revision: u64,
    pub action: u32,
}
/// Host UI can reserve this panel's bounds and suppress interaction with underlying views.
#[derive(Component)]
pub struct BattleUiBlocker;
#[derive(Component)]
pub struct BattleDialogRoot;
#[derive(Component)]
struct Control {
    revision: u64,
    action: u32,
    enabled: bool,
    primary: bool,
}
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BattleInputSystems;

pub(crate) fn install(app: &mut App) {
    app.init_resource::<BattleDialog>()
        .add_message::<BattleAction>()
        .add_systems(
            Update,
            (controls, scroll, inspect_plan).in_set(BattleInputSystems),
        )
        .add_systems(Update, render.in_set(crate::BattleViewSystems));
}
fn controls(
    mut presses: MessageReader<PointerPress>,
    mut events: MessageWriter<BattleAction>,
    controls: Query<&Control>,
    parents: Query<&ChildOf>,
    mut colors: Query<(&Control, &Hovered, &mut BackgroundColor)>,
) {
    for press in presses
        .read()
        .filter(|press| press.button == PointerButton::Primary)
    {
        let mut entity = press.entity;
        loop {
            if let Ok(control) = controls.get(entity) {
                if control.enabled {
                    events.write(BattleAction {
                        revision: control.revision,
                        action: control.action,
                    });
                }
                break;
            }
            let Ok(parent) = parents.get(entity) else {
                break;
            };
            entity = parent.parent();
        }
    }
    for (control, hovered, mut color) in &mut colors {
        color.0 = if !control.enabled {
            Color::srgb(0.13, 0.13, 0.15)
        } else if control.primary {
            if hovered.get() {
                Color::srgb(1., 0.9, 0.65)
            } else {
                Color::srgb(1., 0.8, 0.37)
            }
        } else if hovered.get() {
            Color::srgb(0.30, 0.32, 0.40)
        } else {
            Color::srgb(0.18, 0.20, 0.26)
        };
    }
}
fn line(parent: &mut ChildSpawnerCommands, dialog: &Dialog, value: &DialogText) {
    text_node(parent, dialog, value, Val::Percent(100.), Val::Auto);
}
fn control_label(parent: &mut ChildSpawnerCommands, dialog: &Dialog, value: &DialogText) {
    // The label must fill the button's definite content width. Intrinsic sizing
    // with WordOrCharacter wrapping can otherwise measure it at zero width.
    let available = if dialog.in_scene {
        dialog.width * 0.6 - 32.
    } else {
        dialog.width - 64.
    };
    text_node(
        parent,
        dialog,
        value,
        Val::Px(available.max(1.)),
        Val::Percent(100.),
    );
}
fn text_node(
    parent: &mut ChildSpawnerCommands,
    dialog: &Dialog,
    value: &DialogText,
    max_width: Val,
    width: Val,
) {
    parent.spawn((
        Text::new(value.text.clone()),
        TextFont::from_font_size(value.size).with_font(if value.bold {
            dialog.bold.clone()
        } else {
            dialog.regular.clone()
        }),
        TextColor(value.color),
        TextLayout::new(
            if dialog.in_scene && width == Val::Percent(100.) {
                Justify::Center
            } else {
                Justify::Left
            },
            bevy::text::LineBreak::WordOrCharacter,
        ),
        Node {
            width,
            min_width: Val::Px(0.),
            max_width,
            ..default()
        },
        Pickable::IGNORE,
    ));
}
fn render(
    mut commands: Commands,
    view: Res<BattleDialog>,
    roots: Query<Entity, With<BattleDialogRoot>>,
    mut previous: Local<Option<Dialog>>,
) {
    if *previous == view.0 {
        return;
    }
    *previous = view.0.clone();
    for root in &roots {
        commands.entity(root).despawn();
    }
    let Some(dialog) = &view.0 else {
        return;
    };
    if dialog.in_scene {
        render_scene(&mut commands, dialog);
        return;
    }
    commands
        .spawn((
            BattleDialogRoot,
            BattleUiBlocker,
            Hovered::default(),
            ScrollPosition::default(),
            Pickable::default(),
            GlobalZIndex(9),
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(dialog.left),
                top: Val::Px(dialog.top),
                width: Val::Px(dialog.width),
                max_height: Val::Px(dialog.max_height),
                overflow: Overflow::scroll_y(),
                flex_direction: FlexDirection::Column,
                padding: UiRect::all(Val::Px(18.)),
                row_gap: Val::Px(10.),
                border: UiRect::all(Val::Px(2.)),
                border_radius: BorderRadius::all(Val::Px(12.)),
                ..default()
            },
            BackgroundColor(Color::srgb(0.05, 0.05, 0.07)),
            BorderColor::all(dialog.accent),
        ))
        .with_children(|root| {
            for value in &dialog.heading {
                line(root, dialog, value);
            }
            root.spawn((
                Node {
                    flex_direction: FlexDirection::Column,
                    padding: UiRect::all(Val::Px(10.)),
                    row_gap: Val::Px(4.),
                    flex_shrink: 0.,
                    border_radius: BorderRadius::all(Val::Px(8.)),
                    ..default()
                },
                BackgroundColor(Color::srgb(0.25, 0.08, 0.08)),
            ))
            .with_children(|intent| {
                for value in &dialog.intent {
                    line(intent, dialog, value);
                }
            });
            for value in &dialog.details {
                line(root, dialog, value);
            }
            root.spawn(Node {
                column_gap: Val::Px(10.),
                row_gap: Val::Px(8.),
                flex_wrap: FlexWrap::Wrap,
                flex_shrink: 0.,
                ..default()
            })
            .with_children(|row| {
                for control in &dialog.controls {
                    row.spawn((
                        Control {
                            revision: dialog.revision,
                            action: control.action,
                            enabled: control.enabled,
                            primary: dialog
                                .scene
                                .as_ref()
                                .is_some_and(|h| h.primary == Some(control.action)),
                        },
                        Hovered::default(),
                        Node {
                            padding: UiRect::axes(Val::Px(12.), Val::Px(8.)),
                            width: Val::Px(180_f32.min((dialog.width - 40.).max(1.))),
                            flex_shrink: 0.,
                            border_radius: BorderRadius::all(Val::Px(6.)),
                            ..default()
                        },
                        BackgroundColor(Color::srgb(0.18, 0.20, 0.26)),
                    ))
                    .with_children(|button| {
                        control_label(
                            button,
                            dialog,
                            &DialogText {
                                text: control.label.clone(),
                                size: 15.,
                                color: if control.enabled {
                                    Color::WHITE
                                } else {
                                    Color::srgb(0.5, 0.5, 0.5)
                                },
                                bold: false,
                            },
                        )
                    });
                }
            });
            for value in &dialog.footer {
                line(root, dialog, value);
            }
        });
}

fn scroll(
    mut wheel: MessageReader<bevy::input::mouse::MouseWheel>,
    mut panels: Query<(&Hovered, &ComputedNode, &mut ScrollPosition), With<BattleDialogRoot>>,
) {
    let delta: f32 = wheel
        .read()
        .map(|event| {
            event.y
                * if event.unit == bevy::input::mouse::MouseScrollUnit::Line {
                    28.
                } else {
                    1.
                }
        })
        .sum();
    for (hovered, node, mut position) in &mut panels {
        if hovered.get() {
            let limit =
                ((node.content_size().y - node.size().y) * node.inverse_scale_factor()).max(0.);
            position.0.y = (position.0.y - delta).clamp(0., limit);
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn fixture() -> Dialog {
        Dialog {
            revision: 7,
            in_scene: false,
            meters: None,
            scene: None,
            left: 10.,
            top: 10.,
            width: 400.,
            max_height: 500.,
            regular: default(),
            bold: default(),
            accent: Color::WHITE,
            heading: vec![DialogText {
                text: "Opponent".into(),
                size: 20.,
                color: Color::WHITE,
                bold: true,
            }],
            intent: vec![],
            details: vec![],
            footer: vec![],
            controls: vec![
                DialogControl {
                    hint: None,
                    action: 42,
                    label: "Answer".into(),
                    enabled: true,
                },
                DialogControl {
                    hint: None,
                    action: 99,
                    label: "Unavailable".into(),
                    enabled: false,
                },
            ],
        }
    }
    fn app() -> App {
        let mut app = App::new();
        app.insert_resource(BattleDialog(Some(fixture())))
            .add_message::<PointerPress>()
            .add_message::<BattleAction>()
            .add_systems(Update, (render, controls).chain());
        app
    }
    fn press(entity: Entity) -> PointerPress {
        PointerPress {
            entity,
            pointer: bevy::picking::events::Pointer::new(
                bevy::picking::pointer::PointerId::Mouse,
                bevy::picking::pointer::Location {
                    target: bevy::camera::NormalizedRenderTarget::None {
                        width: 1,
                        height: 1,
                    },
                    position: Vec2::ZERO,
                },
            ),
            button: PointerButton::Primary,
            count: 1,
            hit: bevy::picking::backend::HitData {
                camera: Entity::PLACEHOLDER,
                depth: 0.,
                position: None,
                normal: None,
                extra: None,
            },
        }
    }
    #[test]
    fn scene_buttons_have_visible_labels_with_real_font_layout() {
        use bevy::camera::RenderTarget;
        let mut app = App::new();
        app.add_plugins(AssetPlugin::default())
            .init_asset::<bevy::shader::Shader>()
            .init_asset_loader::<bevy::shader::ShaderLoader>();
        app.add_plugins(
            DefaultPlugins
                .build()
                .disable::<AssetPlugin>()
                .disable::<bevy::log::LogPlugin>()
                .disable::<bevy::audio::AudioPlugin>()
                .disable::<bevy::gilrs::GilrsPlugin>()
                .disable::<bevy::winit::WinitPlugin>()
                .disable::<bevy::render::RenderPlugin>()
                .disable::<bevy::render::pipelined_rendering::PipelinedRenderingPlugin>()
                .set(WindowPlugin {
                    primary_window: None,
                    ..default()
                }),
        );
        let font = app
            .world_mut()
            .resource_mut::<Assets<Font>>()
            .add(Font::from_bytes(
                include_bytes!("../../../assets/fonts/DejaVuSans.ttf").to_vec(),
            ));
        let mut dialog = fixture();
        dialog.in_scene = true;
        dialog.width = 968.;
        dialog.max_height = 500.;
        dialog.regular = font.clone();
        dialog.bold = font;
        let label = |s: &str| DialogText {
            text: s.into(),
            size: 15.,
            color: Color::WHITE,
            bold: true,
        };
        dialog.scene = Some(SceneHud {
            projected_loss: [0.6, 0.3],
            projected_shield: None,
            actions: 3,
            budget: "3 actions".into(),
            primary: Some(42),
            caption: Some(label("Invoice the Insult")),
        });
        dialog.intent = vec![
            label("ROUND 1   /   INCOMING −10 HP"),
            label("Grit 1  ›  Expose 2  ›  6  ›  4"),
        ];
        app.insert_resource(BattleDialog(Some(dialog)))
            .add_systems(Update, render);
        app.world_mut().spawn((
            Camera2d,
            IsDefaultUiCamera,
            RenderTarget::None {
                size: UVec2::new(1000, 800),
            },
        ));
        app.finish();
        app.cleanup();
        for in_scene in [true, false] {
            for width in [968., 360.] {
                {
                    let mut view = app.world_mut().resource_mut::<BattleDialog>();
                    let dialog = view.0.as_mut().unwrap();
                    dialog.in_scene = in_scene;
                    dialog.width = width;
                    dialog.controls[0].label = "Play a card with a longer translated name".into();
                }
                for _ in 0..5 {
                    app.update();
                }
                let world = app.world_mut();
                let mut count = 0;
                for (_, bounds, children) in world
                    .query::<(&Control, &ComputedNode, &Children)>()
                    .iter(world)
                {
                    let label_bounds = world.get::<ComputedNode>(children[0]).unwrap();
                    assert!(label_bounds.size().x > 10., "Label has no usable width");
                    assert!(label_bounds.size().y > 10., "Label has no usable height");
                    assert!(bounds.size().x >= label_bounds.size().x + 23.);
                    assert!(bounds.size().y >= label_bounds.size().y + 15.);
                    assert!(bounds.size().x <= width);
                    count += 1;
                }
                assert_eq!(count, 2);
                if in_scene && width >= 900. {
                    for label in [
                        "3 actions",
                        "Invoice the Insult",
                        "ROUND 1   /   INCOMING −10 HP",
                    ] {
                        let (_, node) = world
                            .query::<(&Text, &ComputedNode)>()
                            .iter(world)
                            .find(|(text, _)| text.0 == label)
                            .expect("visible HUD label");
                        assert!(
                            node.size().x > 50. && node.size().y > 10. && node.size().y < 30.,
                            "{label} should fit one line, got {:?}",
                            node.size()
                        );
                    }
                }
            }
        }
    }
    #[test]
    fn dialog_is_retained_until_its_data_changes_and_removed_on_close() {
        let mut app = app();
        app.update();
        let root = app
            .world_mut()
            .query_filtered::<Entity, With<BattleDialogRoot>>()
            .single(app.world())
            .unwrap();
        assert!(app.world().get::<BattleUiBlocker>(root).is_some());
        app.update();
        assert!(app.world().get_entity(root).is_ok());
        app.world_mut()
            .resource_mut::<BattleDialog>()
            .0
            .as_mut()
            .unwrap()
            .heading[0]
            .text = "Changed".into();
        app.update();
        assert!(app.world().get_entity(root).is_err());
        app.world_mut().resource_mut::<BattleDialog>().0 = None;
        app.update();
        assert_eq!(
            app.world_mut()
                .query::<&Control>()
                .iter(app.world())
                .count(),
            0
        );
    }
    #[test]
    fn enabled_control_emits_host_action_and_revision_through_child_clicks() {
        let mut app = app();
        app.update();
        let (enabled, disabled) = {
            let mut enabled = None;
            let mut disabled = None;
            for (entity, control, children) in app
                .world_mut()
                .query::<(Entity, &Control, &Children)>()
                .iter(app.world())
            {
                if control.enabled {
                    enabled = children.first().copied();
                } else {
                    disabled = Some(entity);
                }
            }
            (enabled.unwrap(), disabled.unwrap())
        };
        app.world_mut().write_message(press(disabled));
        app.update();
        assert_eq!(
            app.world_mut()
                .resource_mut::<Messages<BattleAction>>()
                .drain()
                .count(),
            0
        );
        app.world_mut().write_message(press(enabled));
        app.update();
        let actions: Vec<_> = app
            .world_mut()
            .resource_mut::<Messages<BattleAction>>()
            .drain()
            .collect();
        assert_eq!(actions.len(), 1);
        assert_eq!(actions[0].revision, 7);
        assert_eq!(actions[0].action, 42);
    }
}

fn render_scene(commands: &mut Commands, dialog: &Dialog) {
    commands
        .spawn((
            BattleDialogRoot,
            Pickable::IGNORE,
            GlobalZIndex(9),
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(dialog.left),
                top: Val::Px(dialog.top),
                width: Val::Px(dialog.width),
                height: Val::Px(dialog.max_height),
                ..default()
            },
        ))
        .with_children(|root| {
            let panel = Color::srgba(0.035, 0.03, 0.11, 0.92);
            let center = (dialog.width * 0.37).min(515.);
            let wing = (dialog.width - center) / 2. - 10.;
            for (index, values, tint) in [
                (0, &dialog.details, Color::srgb(0.16, 0.92, 0.83)),
                (1, &dialog.heading, Color::srgb(1., 0.33, 0.32)),
            ] {
                root.spawn((
                    BattleUiBlocker,
                    Node {
                        position_type: PositionType::Absolute,
                        left: Val::Px(if index == 0 { 0. } else { dialog.width - wing }),
                        width: Val::Px(wing),
                        padding: UiRect::all(Val::Px(12.)),
                        flex_direction: FlexDirection::Column,
                        row_gap: Val::Px(6.),
                        border: UiRect::top(Val::Px(3.)),
                        ..default()
                    },
                    BackgroundColor(panel),
                    BorderColor::all(tint),
                ))
                .with_children(|side| {
                    if let Some(first) = values.first() {
                        line(side, dialog, first);
                    }
                    if let Some(meters) = dialog.meters {
                        let life = meters[index].clamp(0., 1.);
                        let loss = dialog
                            .scene
                            .as_ref()
                            .map_or(0., |h| h.projected_loss[index].clamp(0., life));
                        side.spawn((
                            Node {
                                height: Val::Px(12.),
                                width: Val::Percent(100.),
                                // Keep solid HP anchored to the outside of either bar.
                                flex_direction: if index == 0 {
                                    FlexDirection::Row
                                } else {
                                    FlexDirection::RowReverse
                                },
                                ..default()
                            },
                            BackgroundColor(Color::srgb(0.21, 0.15, 0.28)),
                        ))
                        .with_child((
                            Node {
                                width: Val::Percent(100. * (life - loss)),
                                height: Val::Percent(100.),
                                ..default()
                            },
                            BackgroundColor(tint),
                        ))
                        .with_children(|bar| {
                            if loss > 0. {
                                bar.spawn((
                                    Node {
                                        width: Val::Percent(100. * loss),
                                        height: Val::Percent(100.),
                                        overflow: Overflow::clip(),
                                        ..default()
                                    },
                                    BackgroundColor(Color::srgb(0.52, 0.19, 0.27)),
                                ))
                                .with_children(|stripes| {
                                    for _ in 0..(wing * loss / 10.).ceil() as usize + 1 {
                                        stripes.spawn((
                                            Node {
                                                width: Val::Px(5.),
                                                height: Val::Px(18.),
                                                margin: UiRect::right(Val::Px(5.)),
                                                flex_shrink: 0.,
                                                ..default()
                                            },
                                            UiTransform::from_rotation(Rot2::degrees(25.)),
                                            BackgroundColor(if index == 0 {
                                                Color::srgb(1., 0.52, 0.41)
                                            } else {
                                                dialog.accent
                                            }),
                                        ));
                                    }
                                });
                            }
                        });
                    }
                    for value in values.iter().skip(1) {
                        line(side, dialog, value);
                    }
                });
            }
            root.spawn((
                BattleUiBlocker,
                Hovered::default(),
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px((dialog.width - center) / 2.),
                    width: Val::Px(center),
                    padding: UiRect::all(Val::Px(12.)),
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(5.),
                    border: UiRect::top(Val::Px(3.)),
                    ..default()
                },
                BackgroundColor(panel),
                BorderColor::all(dialog.accent),
            ))
            .with_children(|intent| {
                for value in &dialog.intent {
                    text_node(
                        intent,
                        dialog,
                        value,
                        Val::Percent(100.),
                        Val::Percent(100.),
                    );
                }
                if !dialog.footer.is_empty() {
                    intent
                        .spawn((
                            HoverDetails,
                            Node {
                                display: Display::None,
                                flex_direction: FlexDirection::Column,
                                row_gap: Val::Px(5.),
                                ..default()
                            },
                            Pickable::IGNORE,
                        ))
                        .with_children(|list| {
                            for value in &dialog.footer {
                                line(list, dialog, value);
                            }
                        });
                }
            });
            if let Some(hud) = &dialog.scene {
                if let Some(caption) = &hud.caption {
                    root.spawn((
                        Node {
                            position_type: PositionType::Absolute,
                            top: Val::Percent(25.),
                            width: Val::Percent(100.),
                            justify_content: JustifyContent::Center,
                            ..default()
                        },
                        Pickable::IGNORE,
                    ))
                    .with_children(|row| {
                        let width = (caption.text.chars().count() as f32 * caption.size * 0.67
                            + 30.)
                            .min(dialog.width * 0.52);
                        row.spawn((
                            Node {
                                padding: UiRect::all(Val::Px(8.)),
                                width: Val::Px(width),
                                ..default()
                            },
                            BackgroundColor(panel),
                            Pickable::IGNORE,
                        ))
                        .with_children(|label| {
                            text_node(
                                label,
                                dialog,
                                caption,
                                Val::Percent(100.),
                                Val::Percent(100.),
                            )
                        });
                    });
                }
                root.spawn((
                    Node {
                        position_type: PositionType::Absolute,
                        bottom: Val::Px(8.),
                        left: Val::Px(0.),
                        padding: UiRect::all(Val::Px(10.)),
                        column_gap: Val::Px(6.),
                        align_items: AlignItems::Center,
                        ..default()
                    },
                    BackgroundColor(panel),
                    Pickable::IGNORE,
                ))
                .with_children(|bar| {
                    for i in 0..3.max(hud.actions) {
                        bar.spawn((
                            Node {
                                width: Val::Px(10.),
                                height: Val::Px(10.),
                                margin: UiRect::all(Val::Px(2.)),
                                ..default()
                            },
                            BackgroundColor(if i < hud.actions {
                                dialog.accent
                            } else {
                                Color::srgb(0.29, 0.25, 0.38)
                            }),
                            UiTransform::from_rotation(Rot2::degrees(45.)),
                            Pickable::IGNORE,
                        ));
                    }
                    bar.spawn((
                        Text::new(hud.budget.clone()),
                        TextFont::from_font_size(14.).with_font(dialog.bold.clone()),
                        TextColor(Color::WHITE),
                        TextLayout::no_wrap(),
                        Pickable::IGNORE,
                    ));
                });
            }
            root.spawn((
                BattleUiBlocker,
                Node {
                    position_type: PositionType::Absolute,
                    right: Val::Px(0.),
                    bottom: Val::Px(8.),
                    width: Val::Px(dialog.width * 0.73),
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    row_gap: Val::Px(8.),
                    ..default()
                },
            ))
            .with_children(|bar| {
                bar.spawn(Node {
                    width: Val::Percent(100.),
                    column_gap: Val::Px(12.),
                    row_gap: Val::Px(8.),
                    flex_wrap: FlexWrap::Wrap,
                    justify_content: JustifyContent::End,
                    ..default()
                })
                .with_children(|row| {
                    for control in &dialog.controls {
                        let primary = dialog
                            .scene
                            .as_ref()
                            .is_some_and(|h| h.primary == Some(control.action));
                        row.spawn((
                            Control {
                                revision: dialog.revision,
                                action: control.action,
                                enabled: control.enabled,
                                primary,
                            },
                            Hovered::default(),
                            Node {
                                padding: UiRect::axes(Val::Px(16.), Val::Px(10.)),
                                width: Val::Px(if dialog.scene.is_some() {
                                    (dialog.width * 0.73 / dialog.controls.len() as f32 - 12.)
                                        .clamp(
                                            112.,
                                            if control.label.chars().count() > 16 {
                                                285.
                                            } else {
                                                160.
                                            },
                                        )
                                } else {
                                    (dialog.width * 0.6).min(200.)
                                }),
                                border: UiRect::bottom(Val::Px(3.)),
                                flex_shrink: 0.,
                                border_radius: BorderRadius::all(Val::Px(4.)),
                                ..default()
                            },
                            BackgroundColor(if primary {
                                dialog.accent
                            } else {
                                Color::srgb(0.10, 0.08, 0.19)
                            }),
                            BorderColor::all(dialog.accent),
                        ))
                        .with_children(|button| {
                            control_label(
                                button,
                                dialog,
                                &DialogText {
                                    text: control.label.clone(),
                                    size: 15.,
                                    color: if primary && control.enabled {
                                        Color::srgb(0.1, 0.07, 0.14)
                                    } else if control.enabled {
                                        Color::WHITE
                                    } else {
                                        Color::srgb(0.45, 0.45, 0.45)
                                    },
                                    bold: primary,
                                },
                            );
                            if let Some(hint) = &control.hint {
                                button.spawn((
                                    HoverDetails,
                                    Node {
                                        display: Display::None,
                                        position_type: PositionType::Absolute,
                                        right: Val::Px(0.),
                                        bottom: Val::Percent(115.),
                                        width: Val::Px(330.),
                                        padding: UiRect::all(Val::Px(12.)),
                                        border: UiRect::left(Val::Px(3.)),
                                        ..default()
                                    },
                                    BackgroundColor(Color::srgba(0.05, 0.04, 0.12, 0.97)),
                                    BorderColor::all(dialog.accent),
                                    Pickable::IGNORE,
                                )).with_child((
                                    Text::new(hint.clone()),
                                    TextFont::from_font_size(14.).with_font(dialog.bold.clone()),
                                    TextColor(Color::WHITE),
                                    Pickable::IGNORE,
                                ));
                            }
                        });
                    }
                });
            });
        });
}
