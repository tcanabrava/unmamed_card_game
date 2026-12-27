//! Roll dialog and presentation clock for DicePlugin.
use crate::prelude::*;
use ht_core::game::DiceRoll;

mod opening;

#[derive(Resource, Default)]
pub(crate) struct RouteRoll(pub Option<DiceRoll>);

#[derive(bevy::ecs::system::SystemParam)]
pub(crate) struct RollContext<'w> {
    state: Option<Res<'w, UiState>>,
    route: Option<Res<'w, RouteRoll>>,
    options: Option<Res<'w, crate::battle_options::BattleOptions>>,
    reduced: Option<Res<'w, ht_battle_view::ReducedMotion>>,
}

impl RollContext<'_> {
    fn current(&self) -> Option<(u64, &DiceRoll)> {
        if let Some(state) = &self.state {
            Some((state.game.seed, state.game.dice_roll.as_ref()?))
        } else {
            Some((0, self.route.as_ref()?.0.as_ref()?))
        }
    }
}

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
    /// A roll is on show, or about to be on this frame.
    pub fn pending(&self, game: &Game) -> bool {
        self.active
            || game
                .dice_roll
                .as_ref()
                .is_some_and(|roll| self.observed != Some((game.seed, roll.sequence)))
    }
}
#[derive(Component)]
pub(crate) struct DiceRoot;
#[derive(Component)]
pub(crate) enum DicePhase {
    Rolling,
    Result,
}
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
    context: RollContext,
    fonts: Option<Res<Fonts>>,
    mut presentation: ResMut<Presentation>,
    mut roller: ResMut<DiceRoller>,
    scene: Option<Res<DiceScene>>,
    roots: Query<Entity, With<DiceRoot>>,
    buttons: Query<(), With<DiceAdvance>>,
    windows: Query<&Window>,
    time: Res<Time>,
    mut flights: Query<(&mut DiceFlyIn, &mut UiTransform)>,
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
    let Some((seed, roll)) = context.current() else {
        for e in &roots {
            commands.entity(e).despawn();
        }
        presentation.active = false;
        roller.stop();
        presentation.observed = None;
        return;
    };
    let key = (seed, roll.sequence);
    let just_started = presentation.observed != Some(key);
    // Movement rolls play in the dock: nothing to read, nothing to dismiss.
    let docked = roll.sides == 6 && context.state.is_some();
    if just_started {
        // Loaded results are already observed; only a new rules event rolls here.
        presentation.observed = Some(key);
        presentation.active = true;
        presentation.awaiting_command = roll.sides == 20;
        if presentation.awaiting_command {
            roller.show_preview(roll.sides, 1);
        } else if roll.sides == 4 {
            roller.start_at_speed(
                4,
                roll.value,
                context.options.as_ref().map_or(1., |o| o.timing.rate()),
            );
        } else {
            roller.start(roll.sides, roll.value);
        }
        for e in &roots {
            commands.entity(e).despawn();
        }
        if docked {
            return;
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
                    match roll.sides {
                        4 => 0.49,
                        6 => 0.82,
                        _ => 0.55,
                    },
                )),
            ))
            .with_children(|root| {
                if roll.sides == 4 {
                    opening::panel(root, &fonts, &scene, roll.value);
                    return;
                }
                root.spawn((
                    Node {
                        width: Val::Px(440.),
                        max_width: Val::Percent(90.),
                        padding: UiRect::all(Val::Px(30.)),
                        row_gap: Val::Px(18.),
                        align_items: AlignItems::Center,
                        flex_direction: FlexDirection::Column,
                        border: UiRect::all(Val::Px(5.)),
                        border_radius: BorderRadius::all(Val::Px(15.)),
                        ..default()
                    },
                    framed(),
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
                        TAB,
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
                    // What it takes, then what it was, in the same place.
                    let line = || Node {
                        grid_row: GridPlacement::start(1),
                        grid_column: GridPlacement::start(1),
                        justify_self: JustifySelf::Center,
                        ..default()
                    };
                    let centered = || TextLayout::justify(Justify::Center);
                    panel
                        .spawn((
                            Node {
                                display: Display::Grid,
                                width: Val::Percent(100.),
                                ..default()
                            },
                            Pickable::IGNORE,
                        ))
                        .with_children(|lines| {
                            if let Some(state) = context.state.as_ref().filter(|_| roll.sides == 20) {
                                let bonus = state.game.student.grades - 10;
                                let need = (state.data.config.final_exam.target - bonus).clamp(2, 20);
                                lines.spawn((
                                    DicePhase::Rolling,
                                    bold(
                                        &fonts,
                                        msg("exam-roll-need")
                                            .arg("need", need)
                                            .arg("bonus", signed(bonus)),
                                        17.,
                                        INK,
                                    ),
                                    centered(),
                                    line(),
                                ));
                            }
                            lines.spawn((
                                DicePhase::Result,
                                Visibility::Hidden,
                                bold(&fonts, roll.explanation.clone(), 17., INK),
                                centered(),
                                line(),
                            ));
                        });
                    panel
                        .spawn((
                            DiceAdvance,
                            Node {
                                padding: UiRect::axes(Val::Px(24.), Val::Px(12.)),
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
                            bold(&fonts, msg("ux-dice-reveal"), 16., INK),
                        ));
                });
            });
    }
    if !presentation.active {
        roller.stop();
        return;
    }
    if docked {
        if context.reduced.as_ref().is_some_and(|r| r.0) || (!just_started && (advance || clicked)) {
            roller.reveal();
        }
        if !roller.busy() || roller.revealed() {
            roller.stop();
            presentation.active = false;
        }
        return;
    }
    // The key that requested a roll must not also skip its animation.
    if !just_started && (advance || clicked) {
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
        if roll.sides == 4 {
            roller.reveal();
        } else if !presentation.awaiting_command {
            roller.skip();
        }
    }
    if roll.sides == 4 && context.reduced.as_ref().is_some_and(|r| r.0) {
        roller.reveal();
    }
}

// Switch the caption, button and action diamonds on the exact frame that
// the dice camera highlights the face, including a reduced-motion roll.
pub(crate) fn sync_dice(
    context: RollContext,
    presentation: Res<Presentation>,
    roller: Res<DiceRoller>,
    mut phases: Query<(&DicePhase, &mut Visibility)>,
    mut prompts: Query<&mut TranslatedText, With<DiceAdvanceLabel>>,
) {
    if !presentation.busy() {
        return;
    }
    let Some((_, roll)) = context.current() else {
        return;
    };
    for mut prompt in &mut prompts {
        prompt.0 = msg(if presentation.awaiting_command {
            "ux-dice-roll-command"
        } else if roller.revealed() || !roller.busy() {
            "ux-dice-continue"
        } else if roll.sides == 4 {
            "battle-d4-reveal"
        } else {
            "ux-dice-reveal"
        });
    }
    let landed = !presentation.awaiting_command && (roller.revealed() || !roller.busy());
    for (phase, mut visible) in &mut phases {
        *visible = if matches!(phase, DicePhase::Result) == landed {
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
            skip_opening: false,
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
            .add_systems(Update, present_dice.before(ht_dice_view::DiceViewSystems))
            .add_systems(Update, sync_dice.after(ht_dice_view::DiceViewSystems));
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
        let dialogs = |app: &mut App| {
            app.world_mut().query_filtered::<Entity, With<DiceRoot>>().iter(app.world()).count()
        };
        assert!(app.world().resource::<Presentation>().busy());
        assert!(app.world().resource::<DiceRoller>().busy(), "the die tumbles in the dock");
        assert_eq!(dialogs(&mut app), 0, "movement never opens a dialog");
        app.world_mut()
            .resource_mut::<Time>()
            .advance_by(std::time::Duration::from_secs(3));
        app.update();
        app.update();
        assert!(!app.world().resource::<Presentation>().busy(), "a landed die needs no answer");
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
    playback: Option<Res<crate::battle_feedback::BattlePlayback>>,
    motion: Option<Res<TravelMotion>>,
    intro: Option<Res<OpeningCamera>>,
    mut previous: Local<String>,
) {
    let (Some(fonts), Some(scene)) = (fonts, scene) else {
        return;
    };
    let rolling = presentation.active
        && state.game.dice_roll.as_ref().is_some_and(|roll| roll.sides == 6);
    let end_turn = matches!(state.game.phase, Phase::Node)
        .then(|| {
            state.game.node_options().iter()
                .position(|option| matches!(option.kind, ht_core::game::NodeOptionKind::Leave))
        })
        .flatten();
    let beside = dock_place(&state);
    let shown = !(beside.is_some() && intro.is_some_and(|i| i.flying()))
        && !playback.is_some_and(|p| p.busy())
        && !motion.is_some_and(|m| m.busy())
        && !story_active(&state.game)
        && (!presentation.active || rolling)
        && (end_turn.is_some() || matches!(state.game.phase, Phase::Bus | Phase::Move { .. }));
    let key = format!(
        "{:?}",
        (shown, rolling, beside.is_some(), &state.game.phase, &state.game.position, state.picked, state.game.seed, state.game.student.bus_bonus)
    );
    if shown && !rolling {
        let sides = 6;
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
    let action = matches!(state.game.phase, Phase::Bus).then_some(UiAction::RollBus);
    if let Some(index) = end_turn {
        // The same corner always moves the turn on.
        commands
            .spawn((
                DiceDock,
                GlobalZIndex(20),
                Node {
                    position_type: PositionType::Absolute,
                    right: Val::Px(16.),
                    bottom: Val::Px(CARD_PEEK + 20.),
                    ..default()
                },
            ))
            .with_children(|root| primary_button(root, &fonts, msg("ui-end-turn"), UiAction::NodeOption(index)));
        return;
    }
    // In the corner, or beside the friend's message.
    let Node { left, right, margin, bottom, .. } = beside.unwrap_or(Node {
        right: Val::Px(16.),
        bottom: Val::Px(CARD_PEEK + 20.),
        ..default()
    });
    let mut dock = commands.spawn((
        DiceDock,
        MapUiBlocker,
        GlobalZIndex(20),
        Node {
            position_type: PositionType::Absolute,
            left,
            right,
            margin,
            bottom,
            width: Val::Px(160.),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            padding: UiRect::all(Val::Px(8.)),
            row_gap: Val::Px(8.),
            border: UiRect::all(Val::Px(2.)),
            border_radius: BorderRadius::all(Val::Px(8.)),
            ..default()
        },
        BackgroundColor(NAVY),
        BorderColor::all(if action.is_some() { GOLD } else { FRAME }),
    ));
    dock.with_children(|root| {
        let bonus = state.game.student.bus_bonus;
        if action.is_some() && bonus != 0 {
            root.spawn((
                crate::map_card_fx::Meter("bus"),
                bold(
                    &fonts,
                    msg("card-map-move").arg("amount", signed(bonus)),
                    16.,
                    if bonus > 0 { GOOD } else { BAD },
                ),
            ));
        }
        root.spawn((
            ImageNode::new(scene.image.clone()),
            Node {
                width: Val::Px(if rolling { 140. } else { 110. }),
                height: Val::Px(if rolling { 140. } else { 110. }),
                border_radius: BorderRadius::all(Val::Px(6.)),
                ..default()
            },
            Pickable::IGNORE,
        ));
        // The whole dock rolls; this is what says so.
        let rolls = action.is_some();
        root.spawn((
            Node {
                width: Val::Percent(100.),
                justify_content: JustifyContent::Center,
                padding: UiRect::axes(Val::Px(4.), Val::Px(if rolls { 9. } else { 2. })),
                border_radius: BorderRadius::all(Val::Px(6.)),
                ..default()
            },
            BackgroundColor(if rolls { GOLD } else { Color::NONE }),
            Pickable::IGNORE,
        ))
        .with_child((
            bold(
                &fonts,
                if rolling {
                    msg("movement-die-rolling")
                } else if let Phase::Move { steps } = state.game.phase {
                    msg("movement-budget").arg("count", steps)
                } else {
                    msg("movement-die-roll")
                },
                if rolls { 14. } else { 12. },
                if rolls { INK } else { GOLD },
            ),
            TextLayout::justify(Justify::Center),
        ));
        if !rolling && matches!(state.game.phase, Phase::Move { .. }) {
            button(root, &fonts, msg("ui-stay-here"), Some(UiAction::Travel(state.game.position.clone())));
        }
    });
    if let Some(action) = action {
        dock.insert((
            action,
            Hoverable {
                base: NAVY,
                hover: BUTTON_HOVER,
            },
        ));
    }
}
