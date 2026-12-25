//! Small data-authored arrival dialogue, persisted with the campaign run.
use crate::prelude::*;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum StoryScene {
    Arrival(u8),
    Moment(usize),
}
impl StoryScene {
    fn flag(self) -> u32 {
        match self {
            Self::Arrival(_) => 0,
            Self::Moment(i) => 1 << i,
        }
    }
}
pub(crate) fn story_scene(game: &Game) -> Option<StoryScene> {
    game.nationality?;
    if game.story_page < 3 {
        return Some(StoryScene::Arrival(game.story_page));
    }
    if matches!(game.phase, Phase::GameOver { .. } | Phase::Draft { .. }) {
        return None;
    }
    if game.map_index < game.data.maps.len()
        && (1..=3).contains(&game.map_index)
        && game.story_seen & (1 << (game.map_index - 1)) == 0
    {
        return Some(StoryScene::Moment(game.map_index - 1));
    }
    let scene = match game.phase {
        Phase::Encounter(_) => StoryScene::Moment(3),
        Phase::FinalExam(_) => StoryScene::Moment(4),
        _ => return None,
    };
    (game.story_seen & scene.flag() == 0).then_some(scene)
}
pub(crate) fn story_active(game: &Game) -> bool {
    story_scene(game).is_some()
}
pub(crate) fn advance_story(game: &mut Game) {
    match story_scene(game) {
        Some(StoryScene::Arrival(_)) => game.story_page = (game.story_page + 1).min(3),
        Some(scene) => game.story_seen |= scene.flag(),
        None => {}
    }
}
#[derive(Component)]
pub(crate) struct StoryRoot;
pub(crate) fn render_story(
    mut commands: Commands,
    state: Res<UiState>,
    motion: Option<Res<TravelMotion>>,
    fonts: Option<Res<Fonts>>,
    assets: Res<AssetServer>,
    mut previous: Local<String>,
    roots: Query<Entity, With<StoryRoot>>,
) {
    let Some(fonts) = fonts else { return };
    let scene = if motion.is_some_and(|m| m.busy()) {
        None
    } else {
        story_scene(&state.game)
    };
    let key = format!(
        "{:?}",
        (
            state.game.seed,
            Arc::as_ptr(&state.data) as usize,
            scene,
            state.game.round,
            state.game.student.money
        )
    );
    if *previous == key {
        return;
    }
    *previous = key;
    for e in &roots {
        commands.entity(e).despawn();
    }
    let Some(scene) = scene else {
        return;
    };
    let prefix = match scene {
        StoryScene::Arrival(page) => format!("arrival-{page}"),
        StoryScene::Moment(i) => format!("moment-{i}"),
    };
    let body = msg(format!("{prefix}-body"))
        .arg(
            "country",
            country_text(state.game.nationality.unwrap(), "country"),
        )
        .arg(
            "barriers",
            country_text(state.game.nationality.unwrap(), "description"),
        )
        .arg("money", state.game.student.money)
        .arg("modifiers", state.data.config.max_modifiers)
        .arg(
            "enemy",
            match &state.game.phase {
                Phase::Encounter(enc) => content(
                    "enemy",
                    &enc.enemy,
                    "name",
                    &state.data.enemies[&enc.enemy].name,
                ),
                _ => UiText::Raw(String::new()),
            },
        );
    commands
        .spawn((
            StoryRoot,
            MapUiBlocker,
            GlobalZIndex(800),
            Node {
                position_type: PositionType::Absolute,
                width: Val::Percent(100.),
                height: Val::Percent(100.),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                ..default()
            },
            BackgroundColor(Color::srgba(0.01, 0.025, 0.035, 0.88)),
        ))
        .with_children(|root| {
            root.spawn((
                ScrollablePanel,
                ScrollPosition::default(),
                Node {
                    width: Val::Px(780.),
                    max_width: Val::Percent(92.),
                    max_height: Val::Percent(90.),
                    padding: UiRect::all(Val::Px(26.)),
                    column_gap: Val::Px(26.),
                    border: UiRect::all(Val::Px(2.)),
                    overflow: Overflow::scroll_y(),
                    border_radius: BorderRadius::all(Val::Px(12.)),
                    ..default()
                },
                framed(),
            ))
            .with_children(|outer| {
                portrait(outer, &assets, speaker(&state.game, scene));
                outer
                    .spawn(Node {
                        flex_direction: FlexDirection::Column,
                        row_gap: Val::Px(18.),
                        flex_grow: 1.,
                        flex_basis: Val::Px(0.),
                        min_width: Val::Px(0.),
                        ..default()
                    })
                    .with_children(|panel| {
                        panel.spawn(bold(
                            &fonts,
                            match scene {
                                StoryScene::Arrival(page) => msg("story-page")
                                    .arg("speaker", msg(format!("{prefix}-speaker")))
                                    .arg("page", page as usize + 1)
                                    .arg("total", 3usize),
                                StoryScene::Moment(_) => msg(format!("{prefix}-speaker")),
                            },
                            14.,
                            GOLD,
                        ));
                        panel.spawn(bold(&fonts, msg(format!("{prefix}-title")), 28., TEXT));
                        panel.spawn(text(&fonts, body, 18., TEXT));
                        if scene == StoryScene::Arrival(1) {
                            panel.spawn(text(&fonts, msg(format!("{prefix}-note")), 12., DIM));
                        }
                        if let StoryScene::Moment(i) = scene
                            && i < 3
                        {
                            panel.spawn(bold(
                                &fonts,
                                msg("story-objective")
                                    .arg("objective", objective_text(&state.game)),
                                14.,
                                GOLD,
                            ));
                        }
                        panel.spawn(Node {
                            column_gap: Val::Px(12.),
                            align_items: AlignItems::Center,
                            ..default()
                        }).with_children(|row| {
                            primary_button(
                                row,
                                &fonts,
                                msg(format!("{prefix}-action")),
                                UiAction::StoryNext,
                            );
                            if matches!(scene, StoryScene::Arrival(page) if page > 0) {
                                button(row, &fonts, msg("ui-back"), Some(UiAction::StoryBack));
                            }
                        });
                    });
            });
        });
}

/// Whose picture stands beside the words.
fn speaker(game: &Game, scene: StoryScene) -> &str {
    match (scene, &game.phase) {
        (StoryScene::Arrival(1), _) => "housing_office",
        (StoryScene::Moment(1), _) => "exam_proctor",
        (StoryScene::Moment(2 | 4), _) => "thesis_supervisor",
        (StoryScene::Moment(3), Phase::Encounter(encounter)) => {
            crate::pawns::figure(&encounter.enemy).unwrap_or("student")
        }
        _ => "student",
    }
}

fn portrait(parent: &mut ChildSpawnerCommands, assets: &AssetServer, who: &str) {
    parent
        .spawn((
            Node {
                width: Val::Px(188.),
                height: Val::Px(208.),
                flex_shrink: 0.,
                align_items: AlignItems::End,
                justify_content: JustifyContent::Center,
                border: UiRect::all(Val::Px(2.)),
                border_radius: BorderRadius::all(Val::Px(8.)),
                overflow: Overflow::clip(),
                ..default()
            },
            BackgroundColor(Color::srgb(0.16, 0.27, 0.36)),
            BorderColor::all(FRAME),
            Pickable::IGNORE,
        ))
        .with_child((
            ImageNode::new(assets.load(format!("ui/pawns/{who}.png"))),
            Node { width: Val::Px(180.), height: Val::Px(180.), ..default() },
            Pickable::IGNORE,
        ));
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn arrival_blocks_gameplay_and_dialogue_does_not_advance_time() {
        let data = Arc::new(
            GameData::load(std::path::Path::new(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../assets/data"
            )))
            .unwrap(),
        );
        let game =
            Game::new_campaign(data.clone(), 1867, ht_core::game::Nationality::Avelune).unwrap();
        let mut state = UiState {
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
        state.dispatch(UiAction::RollBus);
        assert!(matches!(state.game.phase, Phase::Bus));
        assert!(state.game.dice_roll.is_none());
        for page in 1..=3 {
            state.dispatch(UiAction::StoryNext);
            assert_eq!(state.game.story_page, page);
            assert_eq!(state.game.round, 1);
        }
        state.dispatch(UiAction::RollBus);
        assert!(matches!(state.game.phase, Phase::Move { .. }));
        assert_eq!(state.game.dice_roll.as_ref().unwrap().sides, 6);
    }
    #[test]
    fn first_encounter_is_acknowledged_once_and_stays_acknowledged_after_resume() {
        let data = Arc::new(
            GameData::load(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/data")).unwrap(),
        );
        let mut game =
            Game::new_campaign(data.clone(), 1867, ht_core::game::Nationality::Avelune).unwrap();
        game.story_page = 3;
        game.roll_bus().unwrap();
        game.travel("rue_strasbourg").unwrap();
        assert!(matches!(game.phase, Phase::Encounter(_)));
        assert_eq!(story_scene(&game), Some(StoryScene::Moment(3)));
        let snapshot = game.snapshot().unwrap();
        let mut old = serde_json::to_value(snapshot.clone()).unwrap();
        old["state"].as_object_mut().unwrap().remove("story_seen");
        let legacy = serde_json::from_value::<ht_core::game::GameSave>(old)
            .unwrap()
            .restore(data.clone())
            .unwrap();
        assert_eq!(story_scene(&legacy), Some(StoryScene::Moment(3)));
        let round = game.round;
        let hand = game.hand.clone();
        advance_story(&mut game);
        assert!(!story_active(&game));
        assert_eq!(game.round, round);
        assert_eq!(game.hand, hand);
        let restored = game.snapshot().unwrap().restore(data).unwrap();
        assert!(!story_active(&restored));
        assert_eq!(restored.story_seen, 8);
    }
    #[test]
    fn chapter_beats_are_once_per_chapter_and_never_appear_during_the_reward_choice() {
        let data = Arc::new(
            GameData::load(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/data")).unwrap(),
        );
        let mut game = Game::new_campaign(data, 1867, ht_core::game::Nationality::Avelune).unwrap();
        game.story_page = 3;
        for chapter in 1..=3 {
            game.map_index = chapter;
            game.phase = Phase::Draft { choices: vec![] };
            assert!(!story_active(&game));
            game.phase = Phase::Bus;
            assert_eq!(story_scene(&game), Some(StoryScene::Moment(chapter - 1)));
            advance_story(&mut game);
            assert!(!story_active(&game));
        }
        assert_eq!(game.story_seen, 7);
        for i in 0..5 {
            assert!(!msg(format!("moment-{i}-title")).english().starts_with("⟦"));
        }
    }
    #[test]
    fn opening_has_three_authored_pages_with_a_concrete_first_action() {
        assert!(msg("arrival-1-note").english().contains("fictional"));
        for page in 0..3 {
            for field in ["title", "speaker", "body", "action"] {
                let text = msg(format!("arrival-{page}-{field}"))
                    .arg("country", "Avelune")
                    .arg("barriers", "Documents accepted")
                    .arg("money", 800)
                    .english();
                assert!(!text.is_empty() && !text.starts_with("⟦"));
            }
        }
        assert!(
            msg("arrival-2-body")
                .arg("money", 800)
                .english()
                .contains("Travel here")
        );
    }
}
