//! Chapter rewards use a separate cursor so browsing never picks a hand card.
use crate::card_gallery::{self as gallery, Gallery, Group};
use crate::prelude::*;

#[derive(Resource, Default)]
pub(crate) struct Focus(pub usize);

#[derive(Component, Clone, Copy)]
pub(crate) enum RewardAction {
    Inspect(usize),
    Keep,
}

pub(crate) fn input(
    mut state: ResMut<UiState>,
    mut focus: ResMut<Focus>,
    keys: Res<ButtonInput<KeyCode>>,
    mut presses: MessageReader<PointerPress>,
    actions: Query<&RewardAction>,
    parents: Query<&ChildOf>,
    mut chooser: ResMut<RunChooser>,
    browser: Res<PileBrowser>,
    playback: Res<crate::battle_feedback::BattlePlayback>,
    presentation: Res<Presentation>,
    travel: Res<TravelMotion>,
) {
    let Phase::Draft { choices } = &state.game.phase else {
        focus.0 = 0;
        presses.clear();
        return;
    };
    if chooser.open
        || browser.open.is_some()
        || playback.busy()
        || presentation.busy()
        || travel.busy()
        || story_active(&state.game)
        || choices.is_empty()
    {
        presses.clear();
        return;
    }
    focus.0 = focus.0.min(choices.len() - 1);
    let click = presses
        .read()
        .filter(|e| e.button == PointerButton::Primary)
        .find_map(|e| {
            let entity = find_up(e.entity, &actions, &parents)?;
            actions.get(entity).ok().copied()
        });
    presses.clear();
    let action = click
        .or_else(|| gallery::navigation(&keys, focus.0, choices.len()).map(RewardAction::Inspect))
        .or_else(|| {
            keys.just_pressed(KeyCode::Enter)
                .then_some(RewardAction::Keep)
        });
    match action {
        Some(RewardAction::Inspect(index)) if index < choices.len() => focus.0 = index,
        Some(RewardAction::Keep) => {
            state.dispatch(UiAction::Draft(focus.0));
            focus.0 = 0;
        }
        _ => return,
    }
    // Enter must not also advance the next chapter on the confirmation frame.
    chooser.consume_keys = true;
}

pub(crate) fn show(
    root: &mut ChildSpawnerCommands,
    fonts: &Fonts,
    state: &UiState,
    size: Vec2,
    choices: &[String],
    selected: usize,
) {
    let game = &state.game;
    let gallery = Gallery {
        group: Group::Reward,
        count: choices.len(),
        selected,
        accent: GOLD,
    };
    root.spawn((MapUiBlocker, gallery::backdrop()))
        .with_children(|panel| {
            gallery.show(
                panel,
                fonts,
                size,
                |header| {
                    header.spawn(bold(fonts, msg("ui-chapter-cleared"), 26., GOLD));
                    header.spawn(text(
                        fonts,
                        msg("ui-choose-one-card-to-take-with-you"),
                        15.,
                        TEXT,
                    ));
                },
                RewardAction::Inspect,
                |face, i| {
                    let id = &choices[i];
                    card_face(face, fonts, state, id);
                    if game.deck_style.synergy(state.data.cards[id].battle) {
                        face.spawn((
                            Node {
                                width: percent(100.),
                                justify_content: JustifyContent::Center,
                                flex_shrink: 0.,
                                padding: UiRect::vertical(px(4.)),
                                border_radius: BorderRadius::bottom(px(11.)),
                                ..default()
                            },
                            BackgroundColor(gallery::MINT),
                        ))
                        .with_child(bold(
                            fonts,
                            game.deck_style.name(),
                            13.,
                            INK,
                        ));
                    }
                },
                |buttons| {
                    let label = if game.hand.len() < state.data.config.hand_max {
                        "draft-keep-hand"
                    } else {
                        "draft-keep-discard"
                    };
                    gallery::control(
                        buttons,
                        fonts,
                        msg(label),
                        Some(RewardAction::Keep),
                        Some(GOLD),
                    );
                },
            );
        });
}

#[test]
fn chapter_preview_is_read_only_until_confirmed() {
    let dir = std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/data"));
    let data = Arc::new(GameData::load(&dir).unwrap());
    let mut game = Game::new(data, 1867);
    game.phase = Phase::Draft {
        choices: vec![
            "been_there_before".into(),
            "mom_sent_money".into(),
            "polite_excuse".into(),
        ],
    };
    let state = crate::playtest::state_for(game);
    let before = serde_json::to_value(state.game.snapshot().unwrap()).unwrap();
    let mut app = App::new();
    app.insert_resource(RunChooser::new(&state, dir))
        .insert_resource(state)
        .init_resource::<ButtonInput<KeyCode>>()
        .init_resource::<Focus>()
        .init_resource::<PileBrowser>()
        .init_resource::<crate::battle_feedback::BattlePlayback>()
        .init_resource::<Presentation>()
        .init_resource::<TravelMotion>()
        .add_message::<PointerPress>()
        .add_systems(Update, input);
    let card = app.world_mut().spawn(RewardAction::Inspect(2)).id();
    app.world_mut().write_message(test_press(card));
    let press = |app: &mut App, key| {
        let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        keys.reset_all();
        keys.press(key);
        app.update();
    };
    // A simultaneous Enter cannot confirm the card we just clicked.
    press(&mut app, KeyCode::Enter);
    assert_eq!(app.world().resource::<Focus>().0, 2);
    press(&mut app, KeyCode::Digit1);
    press(&mut app, KeyCode::ArrowRight);
    assert_eq!(app.world().resource::<Focus>().0, 1);
    let game = &app.world().resource::<UiState>().game;
    assert_eq!(
        serde_json::to_value(game.snapshot().unwrap()).unwrap(),
        before
    );
    let copies = |game: &Game| {
        game.hand
            .iter()
            .chain(&game.deck.draw)
            .chain(&game.deck.discard)
            .filter(|id| id.as_str() == "mom_sent_money")
            .count()
    };
    let original = copies(game);
    press(&mut app, KeyCode::Enter);
    let game = &app.world().resource::<UiState>().game;
    assert_eq!(game.map_index, 1);
    assert_eq!(copies(game), original + 1);
    assert_eq!(app.world().resource::<Focus>().0, 0);
}
