//! Battle controls supplied as presentation data. Hosts translate text and apply actions.
use bevy::picking::{
    hover::Hovered,
    prelude::{PointerButton, PointerPress},
};
use bevy::prelude::*;

#[path = "scene_hud.rs"]
mod scene;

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
    /// Draw the actions as pips; off while the player has no say.
    pub pips: bool,
    pub budget: String,
    /// The one control that moves the fight on, drawn large.
    pub primary: Option<u32>,
    /// The primary control would lose the fight as things stand.
    pub danger: bool,
    pub caption: Option<DialogText>,
    /// Background of the ticket that announces the reply. The host picks text
    /// colours that are readable on it.
    pub paper: Color,
    /// Bottom right end of the corner controls, in window pixels.
    pub corner: Vec2,
    pub companion: Option<Companion>,
}
/// The second opponent's name plate. The figure is part of the button.
#[derive(Clone, PartialEq)]
pub struct Companion {
    pub name: DialogText,
    pub note: Option<DialogText>,
    /// Remaining fraction of health.
    pub life: f32,
    /// Around the picture, in window pixels.
    pub figure: Rect,
    /// Turns to them. Without it the plate only informs.
    pub control: Option<DialogControl>,
}
/// Where a scene shows a control.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ControlPlace {
    /// Stacked in the corner, the primary control last.
    #[default]
    Corner,
    /// Beside the actions left, just above the hand.
    Hand,
}
const CHIP: Color = Color::srgb(0.075, 0.12, 0.18);
const DANGER: Color = Color::srgb(0.72, 0.13, 0.15);
const EDGE: Color = Color::srgb(0.12, 0.12, 0.14);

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
    pub place: ControlPlace,
    /// Asset path of a small picture before the label. Scenes only.
    pub icon: Option<String>,
    /// Keyboard key that does the same, printed small after the label.
    pub key: Option<String>,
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
    danger: bool,
    figure: bool,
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
        color.0 = match (control.enabled, control.primary, hovered.get()) {
            // The rest of the figure stays visible; its plate shows the state.
            _ if control.figure => Color::NONE,
            (false, ..) => Color::srgb(0.13, 0.13, 0.15),
            (_, true, true) if control.danger => Color::srgb(0.86, 0.24, 0.22),
            (_, true, false) if control.danger => DANGER,
            (_, true, true) => Color::srgb(1., 0.92, 0.55),
            (_, true, false) => Color::srgb(1., 0.82, 0.2),
            (_, false, true) => Color::srgb(0.17, 0.27, 0.38),
            (_, false, false) => CHIP,
        };
    }
}
fn line(parent: &mut ChildSpawnerCommands, dialog: &Dialog, value: &DialogText) {
    text_node(parent, dialog, value, Val::Percent(100.), Val::Auto);
}
fn control_label(parent: &mut ChildSpawnerCommands, dialog: &Dialog, value: &DialogText) {
    // The label must fill the button's definite content width. Intrinsic sizing
    // with WordOrCharacter wrapping can otherwise measure it at zero width.
    let available = dialog.width - 64.;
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
        TextLayout::new(Justify::Left, bevy::text::LineBreak::WordOrCharacter),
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
    assets: Option<Res<AssetServer>>,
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
        scene::render(&mut commands, dialog, assets.as_deref());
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
                            danger: false,
                            figure: false,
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
                    place: default(),
                    icon: None,
                    key: None,
                    hint: None,
                    action: 42,
                    label: "Answer".into(),
                    enabled: true,
                },
                DialogControl {
                    place: default(),
                    icon: None,
                    key: None,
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
            pips: true,
            danger: false,
            budget: "3 actions".into(),
            primary: Some(42),
            caption: Some(label("Invoice the Insult")),
            paper: Color::WHITE,
            corner: Vec2::new(980., 640.),
            companion: None,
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
