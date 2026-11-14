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
pub struct DialogText {
    pub text: String,
    pub size: f32,
    pub color: Color,
    pub bold: bool,
}
#[derive(Clone, PartialEq)]
pub struct DialogControl {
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
}
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BattleInputSystems;

pub(crate) fn install(app: &mut App) {
    app.init_resource::<BattleDialog>()
        .add_message::<BattleAction>()
        .add_systems(Update, (controls, scroll).in_set(BattleInputSystems))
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
        } else if hovered.get() {
            Color::srgb(0.30, 0.32, 0.40)
        } else {
            Color::srgb(0.18, 0.20, 0.26)
        };
    }
}
fn line(parent: &mut ChildSpawnerCommands, dialog: &Dialog, value: &DialogText) {
    parent.spawn((
        Text::new(value.text.clone()),
        TextFont::from_font_size(value.size).with_font(if value.bold {
            dialog.bold.clone()
        } else {
            dialog.regular.clone()
        }),
        TextColor(value.color),
        TextLayout::linebreak(bevy::text::LineBreak::WordOrCharacter),
        Node {
            min_width: Val::Px(0.),
            max_width: Val::Percent(100.),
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
                        },
                        Hovered::default(),
                        Node {
                            padding: UiRect::axes(Val::Px(12.), Val::Px(8.)),
                            border_radius: BorderRadius::all(Val::Px(6.)),
                            ..default()
                        },
                        BackgroundColor(Color::srgb(0.18, 0.20, 0.26)),
                    ))
                    .with_children(|button| {
                        line(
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
                    action: 42,
                    label: "Answer".into(),
                    enabled: true,
                },
                DialogControl {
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
