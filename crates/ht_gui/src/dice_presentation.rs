//! Roll dialog and presentation clock for DicePlugin.
use crate::prelude::*;
#[derive(Resource, Default)]
pub(crate) struct Presentation {
    observed: Option<(u64, u64)>,
    elapsed: f32,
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

pub(crate) fn animate_dice(
    mut commands: Commands,
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    mut presses: MessageReader<PointerPress>,
    state: Res<UiState>,
    fonts: Option<Res<Fonts>>,
    mut presentation: ResMut<Presentation>,
    roots: Query<Entity, With<DiceRoot>>,
    mut scene: ResMut<DiceScene>,
    mut body: Single<
        (
            &mut Mesh3d,
            &mut MeshMaterial3d<StandardMaterial>,
            &mut Transform,
        ),
        With<DiceBody>,
    >,
    mut camera: Single<&mut Camera, With<DiceCamera>>,
    mut result: Single<
        (&mut Mesh3d, &mut Visibility),
        (With<DieResult>, Without<DiceBody>, Without<DiceExplanation>),
    >,
    mut explanations: Query<&mut Visibility, (With<DiceExplanation>, Without<DieResult>)>,
) {
    let advance = keys.just_pressed(KeyCode::Enter) || keys.just_pressed(KeyCode::Space);
    let clicked = presses.read().any(|p| p.button == PointerButton::Primary);
    let Some(fonts) = fonts else {
        return;
    };
    let Some(roll) = &state.game.dice_roll else {
        for e in &roots {
            commands.entity(e).despawn();
        }
        presentation.active = false;
        camera.is_active = false;
        presentation.observed = None;
        return;
    };
    let key = (state.game.seed, roll.sequence);
    if presentation.observed != Some(key) {
        // Loaded results are already observed; only a new rules event rolls here.
        presentation.observed = Some(key);
        presentation.elapsed = 0.;
        presentation.active = true;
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
                            width: Val::VMin(36.),
                            max_width: Val::Px(320.),
                            height: Val::VMin(36.),
                            max_height: Val::Px(320.),
                            border_radius: BorderRadius::all(Val::Px(12.)),
                            ..default()
                        },
                        Pickable::IGNORE,
                    ));
                    panel.spawn(text(
                        &fonts,
                        msg("ui-click-enter-to-reveal-then-continue"),
                        12.,
                        DIM,
                    ));
                    panel.spawn((
                        DiceExplanation,
                        Visibility::Hidden,
                        text(&fonts, roll.explanation.clone(), 18., TEXT),
                    ));
                });
            });
    }
    if !presentation.active {
        return;
    }
    if presentation.elapsed > 0.15 && (advance || clicked) {
        presentation.elapsed = if presentation.elapsed < 0.9 { 0.9 } else { 2.2 };
    }
    presentation.elapsed += time.delta_secs();
    let t = presentation.elapsed;
    camera.is_active = true;
    let (mesh, material, transform) = &mut *body;
    let (rim, visibility) = &mut *result;
    scene.pose(
        roll.sides,
        roll.value,
        t,
        (rim, visibility),
        (mesh, material, transform),
    );
    for mut visible in &mut explanations {
        *visible = if t < 0.9 {
            Visibility::Hidden
        } else {
            Visibility::Inherited
        };
    }
    if t >= 2.2 {
        presentation.active = false;
        camera.is_active = false;
        for e in &roots {
            commands.entity(e).despawn();
        }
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
            .add_systems(Startup, setup_dice_scene)
            .add_systems(Update, animate_dice);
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
    }
}
