//! Roll dialog and presentation clock for DicePlugin.
use crate::prelude::*;
#[derive(Resource, Default)]
pub(crate) struct Presentation {
    observed: Option<(u64, u64)>,
    active: bool,
}
impl Presentation {
    /// A loaded snapshot contains a completed rules result, not a pending animation.
    pub fn for_game(game: &Game) -> Self {
        Self {
            observed: game
                .dice_roll
                .as_ref()
                .map(|roll| (game.seed, roll.sequence)),
            ..default()
        }
    }

    pub fn busy(&self) -> bool {
        self.active
    }
}
#[derive(Component)]
pub(crate) struct DiceRoot;
#[derive(Component)]
pub(crate) struct DiceExplanation;
#[derive(Component)]
pub(crate) struct DiceAdvance;
#[derive(Component)]
pub(crate) struct DiceAdvanceLabel;

pub(crate) fn present_dice(
    mut commands: Commands,
    keys: Res<ButtonInput<KeyCode>>,
    mut presses: MessageReader<PointerPress>,
    state: Res<UiState>,
    fonts: Option<Res<Fonts>>,
    mut presentation: ResMut<Presentation>,
    mut roller: ResMut<DiceRoller>,
    scene: Option<Res<DiceScene>>,
    roots: Query<Entity, With<DiceRoot>>,
    mut explanations: Query<&mut Visibility, With<DiceExplanation>>,
    buttons: Query<(), With<DiceAdvance>>,
    mut prompts: Query<&mut TranslatedText, With<DiceAdvanceLabel>>,
) {
    let advance = keys.just_pressed(KeyCode::Enter) || keys.just_pressed(KeyCode::Space);
    let clicked = presses
        .read()
        .any(|p| p.button == PointerButton::Primary && buttons.contains(p.entity));
    let (Some(fonts), Some(scene)) = (fonts, scene) else {
        return;
    };
    let Some(roll) = &state.game.dice_roll else {
        for e in &roots {
            commands.entity(e).despawn();
        }
        presentation.active = false;
        roller.stop();
        presentation.observed = None;
        return;
    };
    let key = (state.game.seed, roll.sequence);
    if presentation.observed != Some(key) {
        // Loaded results are already observed; only a new rules event rolls here.
        presentation.observed = Some(key);
        presentation.active = true;
        roller.start(roll.sides, roll.value);
        for e in &roots {
            commands.entity(e).despawn();
        }
        commands
            .spawn((
                DiceRoot,
                MapUiBlocker,
                GlobalZIndex(900),
                Node {
                    position_type: PositionType::Absolute,
                    width: Val::Percent(100.),
                    height: Val::Percent(100.),
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::Center,
                    ..default()
                },
                BackgroundColor(Color::srgba(0.015, 0.02, 0.03, 0.82)),
            ))
            .with_children(|root| {
                root.spawn((
                    Node {
                        width: Val::Px(540.),
                        max_width: Val::Percent(90.),
                        padding: UiRect::all(Val::Px(30.)),
                        row_gap: Val::Px(18.),
                        align_items: AlignItems::Center,
                        flex_direction: FlexDirection::Column,
                        border_radius: BorderRadius::all(Val::Px(18.)),
                        ..default()
                    },
                    BackgroundColor(PANEL),
                ))
                .with_children(|panel| {
                    panel.spawn(bold(
                        &fonts,
                        if roll.sides == 6 {
                            msg("ui-movement-d6")
                        } else {
                            msg("ui-make-your-case-d20")
                        },
                        22.,
                        GOLD,
                    ));
                    panel.spawn((
                        ImageNode::new(scene.image.clone()),
                        Node {
                            flex_shrink: 0.,
                            min_width: Val::Px(240.),
                            min_height: Val::Px(240.),
                            width: Val::VMin(36.),
                            max_width: Val::Px(320.),
                            height: Val::VMin(36.),
                            max_height: Val::Px(320.),
                            border_radius: BorderRadius::all(Val::Px(12.)),
                            ..default()
                        },
                        Pickable::IGNORE,
                    ));
                    panel.spawn((
                        DiceExplanation,
                        Visibility::Hidden,
                        text(&fonts, roll.explanation.clone(), 18., TEXT),
                    ));
                    panel
                        .spawn((
                            DiceAdvance,
                            Node {
                                padding: UiRect::axes(Val::Px(24.), Val::Px(12.)),
                                border_radius: BorderRadius::all(Val::Px(10.)),
                                ..default()
                            },
                            BackgroundColor(BUTTON),
                            Hoverable {
                                base: BUTTON,
                                hover: BUTTON_HOVER,
                            },
                        ))
                        .with_child((
                            DiceAdvanceLabel,
                            bold(&fonts, msg("ux-dice-reveal"), 16., GOLD),
                        ));
                });
            });
    }
    if !presentation.active {
        roller.stop();
        return;
    }
    if advance || clicked {
        if !roller.busy() || roller.revealed() {
            roller.stop();
            presentation.active = false;
            for e in &roots {
                commands.entity(e).despawn();
            }
            return;
        }
        roller.skip();
    }
    for mut prompt in &mut prompts {
        prompt.0 = msg(if roller.revealed() || !roller.busy() {
            "ux-dice-continue"
        } else {
            "ux-dice-reveal"
        });
    }
    for mut visible in &mut explanations {
        *visible = if roller.revealed() || !roller.busy() {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn loading_a_completed_roll_does_not_replay_it_but_the_next_roll_is_presented() {
        let data = Arc::new(
            GameData::load(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/data")).unwrap(),
        );
        let mut game = Game::new(data.clone(), 1867);
        game.roll_bus().unwrap();
        let presentation = Presentation::for_game(&game);
        let state = UiState {
            game,
            data,
            inspected: None,
            finder: default(),
            dirty: true,
            map_dirty: true,
            log: default(),
            selected: vec![],
            picked: None,
            last_size: Vec2::ZERO,
            recenter: false,
            turn_marker: (0, 0),
        };
        let mut app = App::new();
        app.insert_resource(state)
            .insert_resource(presentation)
            .insert_resource(Fonts {
                regular: default(),
                bold: default(),
            })
            .insert_resource(Time::<()>::default())
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<Assets<Mesh>>()
            .init_resource::<Assets<Image>>()
            .init_resource::<Assets<StandardMaterial>>()
            .add_message::<PointerPress>()
            .add_plugins(ht_dice_view::DiceViewPlugin::default())
            .add_systems(Update, present_dice.before(ht_dice_view::DiceViewSystems));
        app.update();
        assert!(!app.world().resource::<Presentation>().busy());
        assert_eq!(
            app.world_mut()
                .query_filtered::<Entity, With<DiceRoot>>()
                .iter(app.world())
                .count(),
            0
        );
        {
            let mut state = app.world_mut().resource_mut::<UiState>();
            state.game.phase = Phase::Bus;
            state.game.roll_bus().unwrap();
        }
        app.update();
        assert!(app.world().resource::<Presentation>().busy());
        assert_eq!(
            app.world_mut()
                .query_filtered::<Entity, With<DiceRoot>>()
                .iter(app.world())
                .count(),
            1
        );
        app.world_mut()
            .resource_mut::<Time>()
            .advance_by(std::time::Duration::from_secs(3));
        app.update();
        app.update();
        assert!(
            app.world().resource::<Presentation>().busy(),
            "landed dice wait for acknowledgement"
        );
        assert!(!app.world().resource::<DiceRoller>().busy());
        let prompt = app
            .world_mut()
            .query_filtered::<&TranslatedText, With<DiceAdvanceLabel>>()
            .single(app.world())
            .unwrap();
        assert!(prompt.0.english().contains("Continue"));
        let background = app
            .world_mut()
            .query_filtered::<Entity, With<DiceRoot>>()
            .single(app.world())
            .unwrap();
        app.world_mut().write_message(press(background));
        app.update();
        assert!(
            app.world().resource::<Presentation>().busy(),
            "background clicks cannot dismiss a result"
        );
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::Enter);
        app.update();
        assert!(!app.world().resource::<Presentation>().busy());
        assert_eq!(
            app.world_mut()
                .query_filtered::<Entity, With<DiceRoot>>()
                .iter(app.world())
                .count(),
            0
        );
        // A later roll can also be acknowledged through its visible button.
        app.world_mut().resource_mut::<ButtonInput<KeyCode>>().clear();
        {
            let mut state = app.world_mut().resource_mut::<UiState>();
            state.game.phase = Phase::Bus;
            state.game.roll_bus().unwrap();
        }
        app.update();
        app.update();
        let button = app.world_mut().query_filtered::<Entity, With<DiceAdvance>>().single(app.world()).unwrap();
        app.world_mut().write_message(press(button));
        app.update();
        assert!(!app.world().resource::<Presentation>().busy());

    }
    fn press(entity: Entity) -> PointerPress {
        PointerPress {
            entity,
            pointer: bevy::picking::events::Pointer::new(
                PointerId::Mouse,
                bevy::picking::pointer::Location {
                    target: bevy::camera::NormalizedRenderTarget::None {
                        width: 1,
                        height: 1,
                    },
                    position: Vec2::ZERO,
                },
            ),
            button: PointerButton::Primary,
            hit: bevy::picking::backend::HitData {
                camera: Entity::PLACEHOLDER,
                depth: 0.,
                position: None,
                normal: None,
                extra: None,
            },
            count: 1,
        }
    }
}
