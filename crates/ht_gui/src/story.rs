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
    if matches!(game.phase, Phase::GameOver { .. } | Phase::Draft { .. } | Phase::Store) {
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
/// The first fight has been introduced.
pub(crate) fn met_someone(game: &Game) -> bool {
    game.story_seen & StoryScene::Moment(3).flag() != 0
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
    // The opening tells the arrival on the map itself.
    let scene = if motion.is_some_and(|m| m.busy()) || opening(&state).is_some() {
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
            BackgroundColor(Color::srgba(0.01, 0.01, 0.06, 0.45)),
        ))
        .with_children(|root| {
            root.spawn((
                ScrollablePanel,
                ScrollPosition::default(),
                Node {
                    width: px(760.),
                    max_width: percent(94.),
                    max_height: percent(92.),
                    border: UiRect::all(px(5.)),
                    border_radius: BorderRadius::all(px(15.)),
                    overflow: Overflow::scroll_y(),
                    ..default()
                },
                framed(),
            ))
            .with_children(|card| {
                illustration(card, &assets, scene, &state.game);
                card.spawn(Node {
                    flex_direction: FlexDirection::Column,
                    row_gap: px(16.),
                    padding: UiRect { left: px(0.), right: px(26.), top: px(0.), bottom: px(24.) },
                    flex_grow: 1.,
                    flex_basis: px(0.),
                    min_width: px(0.),
                    ..default()
                })
                .with_children(|page| {
                    tab(page, &fonts, msg(format!("{prefix}-speaker")), TAB);
                    let left = UiRect::left(px(24.));
                    page.spawn((bold(&fonts, msg(format!("{prefix}-title")), 28., INK), Node { margin: left, ..default() }));
                    page.spawn((text(&fonts, body, 18., INK), Node { margin: left, flex_grow: 1., ..default() }));
                    if scene == StoryScene::Arrival(1) {
                        page.spawn((text(&fonts, msg("arrival-1-note"), 12., PENCIL), Node { margin: left, ..default() }));
                    }
                    page.spawn(Node {
                        margin: left,
                        column_gap: px(12.),
                        align_items: AlignItems::Center,
                        ..default()
                    })
                    .with_children(|row| {
                        primary_button(row, &fonts, msg(format!("{prefix}-action")), UiAction::StoryNext);
                        if let StoryScene::Arrival(page) = scene {
                            if page > 0 {
                                button(row, &fonts, msg("ui-back"), Some(UiAction::StoryBack));
                            }
                            for dot in 0..3 {
                                row.spawn((
                                    Node { width: px(9.), height: px(9.), border_radius: BorderRadius::all(px(5.)), ..default() },
                                    BackgroundColor(if dot == page { TAB } else { PAPER_BUTTON }),
                                    Pickable::IGNORE,
                                ));
                            }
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

fn backdrop(game: &Game, scene: StoryScene) -> &'static str {
    match (scene, &game.phase) {
        (StoryScene::Arrival(0), _) => "street",
        (StoryScene::Arrival(1), _) => "office",
        (StoryScene::Arrival(_), _) => "grund",
        (StoryScene::Moment(0), _) => "housing",
        (StoryScene::Moment(3), Phase::Encounter(encounter)) => crate::battle_view::art(&encounter.enemy).0,
        (StoryScene::Moment(_), _) => "campus",
    }
}

/// The card's picture: the speaker in front of the place it happens.
fn illustration(card: &mut ChildSpawnerCommands, assets: &AssetServer, scene: StoryScene, game: &Game) {
    card.spawn((
        Node {
            width: px(284.),
            min_height: px(330.),
            flex_shrink: 0.,
            align_self: AlignSelf::Stretch,
            align_items: AlignItems::End,
            justify_content: JustifyContent::Center,
            border: UiRect::right(px(5.)),
            overflow: Overflow::clip(),
            ..default()
        },
        BackgroundColor(TAB),
        BorderColor::all(INK),
        Pickable::IGNORE,
    ))
    .with_children(|art| {
        art.spawn((
            ImageNode {
                image_mode: NodeImageMode::Stretch,
                ..ImageNode::new(assets.load(format!("battle/backgrounds/{}.png", backdrop(game, scene))))
            },
            Node {
                position_type: PositionType::Absolute,
                // Larger than the frame, which clips it.
                left: px(-250.),
                top: px(0.),
                width: px(782.),
                height: px(440.),
                ..default()
            },
            Pickable::IGNORE,
        ));
        let who = speaker(game, scene);
        let mut figure = art.spawn((
            ImageNode::new(assets.load(format!("ui/pawns/{who}.png"))),
            Node { width: px(256.), height: px(256.), margin: UiRect::bottom(px(6.)), ..default() },
            Pickable::IGNORE,
        ));
        if who == "student" {
            figure.insert(StudentPiece);
        }
    });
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
            skip_opening: false,
        };
        state.dispatch(UiAction::RollBus);
        assert!(matches!(state.game.phase, Phase::Bus));
        assert!(state.game.dice_roll.is_none());
        for page in [1, 3] {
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
            msg("opening-rooms-body").english().contains("Travel here")
        );
    }
}
