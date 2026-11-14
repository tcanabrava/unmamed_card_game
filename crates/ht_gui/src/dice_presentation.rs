//! Roll dialog and presentation clock for DicePlugin.
use crate::prelude::*;
#[derive(Resource, Default)]
pub(crate) struct Presentation {
    observed: Option<(u64, u64)>,
    active: bool,
    awaiting_command: bool,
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

    pub fn feedback_ready(&self, sequence: u64, roller: &DiceRoller) -> bool {
        self.observed
            .is_some_and(|(_, observed)| observed == sequence)
            && !self.awaiting_command
            && (roller.revealed() || !roller.busy())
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
#[derive(Component)]
pub(crate) struct DiceFlyIn(Vec2);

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
    windows: Query<&Window>,
    time: Res<Time>,
    mut flights: Query<(&mut DiceFlyIn, &mut UiTransform)>,
    mut prompts: Query<&mut TranslatedText, With<DiceAdvanceLabel>>,
) {
    for (mut flight, mut transform) in &mut flights {
        flight.0 *= (-14. * time.delta_secs()).exp();
        transform.translation = Val2::px(flight.0.x, flight.0.y);
    }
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
        presentation.awaiting_command = roll.sides != 6;
        if presentation.awaiting_command {
            roller.show_preview(roll.sides, 1);
        } else {
            roller.start(roll.sides, roll.value);
        }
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
                BackgroundColor(Color::srgba(
                    0.015,
                    0.02,
                    0.03,
                    if roll.sides == 20 { 0.08 } else { 0.82 },
                )),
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
                    BackgroundColor(if roll.sides == 20 {
                        Color::srgba(0.03, 0.03, 0.05, 0.55)
                    } else {
                        PANEL
                    }),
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
                    let offset = windows.iter().next().map_or(Vec2::ZERO, |window| {
                        Vec2::new(
                            window.width() / 2. - 86.,
                            window.height() / 2. - CARD_PEEK - 90.,
                        )
                    });
                    panel.spawn((
                        DiceFlyIn(offset),
                        UiTransform::from_translation(Val2::px(offset.x, offset.y)),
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
        if presentation.awaiting_command {
            presentation.awaiting_command = false;
            roller.start(roll.sides, roll.value);
        } else if !roller.busy() || roller.revealed() {
            roller.stop();
            presentation.active = false;
            for e in &roots {
                commands.entity(e).despawn();
            }
            return;
        }
        if !presentation.awaiting_command {
            roller.skip();
        }
    }
    for mut prompt in &mut prompts {
        prompt.0 = msg(if presentation.awaiting_command {
            "ux-dice-roll-command"
        } else if roller.revealed() || !roller.busy() {
            "ux-dice-continue"
        } else {
            "ux-dice-reveal"
        });
    }
    for mut visible in &mut explanations {
        *visible = if !presentation.awaiting_command && (roller.revealed() || !roller.busy()) {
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
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .clear();
        {
            let mut state = app.world_mut().resource_mut::<UiState>();
            state.game.phase = Phase::Bus;
            state.game.roll_bus().unwrap();
        }
        app.update();
        app.update();
        let button = app
            .world_mut()
            .query_filtered::<Entity, With<DiceAdvance>>()
            .single(app.world())
            .unwrap();
        app.world_mut().write_message(press(button));
        app.update();
        assert!(!app.world().resource::<Presentation>().busy());
        {
            let mut state = app.world_mut().resource_mut::<UiState>();
            let roll = state.game.dice_roll.as_mut().unwrap();
            roll.sequence += 1;
            roll.sides = 20;
        }
        app.update();
        app.update();
        assert!(app.world().resource::<Presentation>().awaiting_command);
        assert!(
            !app.world().resource::<DiceRoller>().busy(),
            "fight dice must wait for Roll"
        );
        app.world_mut()
            .resource_mut::<Time>()
            .advance_by(std::time::Duration::from_millis(100));
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .reset_all();
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::Enter);
        app.update();
        assert!(!app.world().resource::<Presentation>().awaiting_command);
        assert!(app.world().resource::<DiceRoller>().busy());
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

#[derive(Component)]
pub(crate) struct DiceDock;
pub(crate) fn dice_dock(
    mut commands: Commands,
    state: Res<UiState>,
    presentation: Res<Presentation>,
    fonts: Option<Res<Fonts>>,
    scene: Option<Res<DiceScene>>,
    mut roller: ResMut<DiceRoller>,
    roots: Query<Entity, With<DiceDock>>,
    mut previous: Local<String>,
) {
    let (Some(fonts), Some(scene)) = (fonts, scene) else {
        return;
    };
    let shown = !presentation.active
        && matches!(
            state.game.phase,
            Phase::Bus | Phase::Move { .. } | Phase::Encounter(_)
        );
    let key = format!(
        "{:?}",
        (shown, &state.game.phase, state.picked, state.game.seed)
    );
    if shown {
        let sides = if matches!(state.game.phase, Phase::Encounter(_)) {
            20
        } else {
            6
        };
        let value = state
            .game
            .dice_roll
            .as_ref()
            .filter(|roll| roll.sides == sides)
            .map_or(1, |roll| roll.value);
        roller.show_preview(sides, value);
    }
    if *previous == key {
        return;
    }
    *previous = key;
    for root in &roots {
        commands.entity(root).despawn();
    }
    if !shown {
        return;
    }
    let action = if matches!(state.game.phase, Phase::Bus) {
        Some(UiAction::RollBus)
    } else if matches!(state.game.phase, Phase::Encounter(_)) {
        state
            .picked
            .filter(|index| {
                state
                    .game
                    .hand
                    .get(*index)
                    .is_some_and(|id| state.data.cards[id].kind == CardKind::Action)
            })
            .map(|_| UiAction::PlayPicked)
    } else {
        None
    };
    let mut dock = commands.spawn((
        DiceDock,
        MapUiBlocker,
        GlobalZIndex(20),
        Node {
            position_type: PositionType::Absolute,
            right: Val::Px(16.),
            bottom: Val::Px(CARD_PEEK + 20.),
            width: Val::Px(140.),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            padding: UiRect::all(Val::Px(8.)),
            border_radius: BorderRadius::all(Val::Px(14.)),
            ..default()
        },
        BackgroundColor(PANEL),
    ));
    dock.with_children(|root| {
        root.spawn((
            ImageNode::new(scene.image.clone()),
            Node {
                width: Val::Px(110.),
                height: Val::Px(110.),
                ..default()
            },
            Pickable::IGNORE,
        ));
        root.spawn(text(
            &fonts,
            if let Phase::Move { steps } = state.game.phase {
                msg("movement-budget").arg("count", steps)
            } else {
                msg(if matches!(state.game.phase, Phase::Bus) {
                    "movement-die-roll"
                } else if action.is_some() {
                    "ux-dice-roll-command"
                } else {
                    "ux-dice-select-card"
                })
            },
            12.,
            GOLD,
        ));
    });
    if let Some(action) = action {
        dock.insert((
            action,
            Hoverable {
                base: PANEL,
                hover: BUTTON_HOVER,
            },
        ));
    }
}
