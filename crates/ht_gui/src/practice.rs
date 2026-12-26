//! Standalone campaign battle harness used by the mock_battle example.
use crate::battle_actions::FightActions;
use crate::battle_feedback::BattlePlayback;
use crate::prelude::*;
use ht_core::data::BattleSeason;
use std::path::PathBuf;

#[derive(Resource)]
struct Practice {
    assets: PathBuf,
    enemy: String,
    seed: u64,
    error: Option<String>,
    hand: Option<String>,
    style: DeckStyle,
    season: BattleSeason,
}

impl Practice {
    fn deal(&self, data: Arc<GameData>) -> Result<Game, String> {
        let mut game =
            Game::practice_in_season(data, self.seed, &self.enemy, self.style, self.season)?;
        game.look = stored_look();
        if let Some(cards) = &self.hand {
            let ids: Vec<_> = cards.split(',').map(str::trim).collect();
            if ids.len() != game.hand.len() {
                return Err(format!(
                    "--hand needs {} comma-separated card IDs",
                    game.hand.len()
                ));
            }
            for (i, id) in ids.into_iter().enumerate() {
                if !game.data.cards.contains_key(id) {
                    return Err(format!("Unknown student card '{id}'"));
                }
                // Reorder starter cards when possible. A non-starter replaces
                // one card in this practice deck only.
                if let Some(j) = game.hand[i..].iter().position(|c| c == id) {
                    game.hand.swap(i, i + j);
                } else if let Some(c) = game.deck.draw.iter_mut().find(|c| *c == id) {
                    std::mem::swap(&mut game.hand[i], c);
                } else {
                    game.hand[i] = id.to_owned();
                }
            }
        }
        Ok(game)
    }

    fn load(&self) -> Result<(Game, FightActions), String> {
        let data = GameData::load(self.assets.join("data")).map_err(|errors| errors.join("\n"))?;
        let game = self.deal(Arc::new(data))?;
        let actions = FightActions::load(self.assets.join("battle/actions.json"))?;
        Ok((game, actions))
    }
}

/// Run the game UI without a city, campaign progress, or save slot.
pub fn run_practice(
    assets: PathBuf,
    enemy: String,
    seed: u64,
    hand: Option<String>,
    style: DeckStyle,
    season: BattleSeason,
    check: bool,
    screenshot: Option<String>,
) -> Result<(), String> {
    let practice = Practice {
        assets: assets
            .canonicalize()
            .map_err(|e| format!("{}: {e}", assets.display()))?,
        enemy,
        hand,
        style,
        season,
        seed,
        error: None,
    };
    let (game, actions) = practice.load()?;
    if check {
        for id in game.data.enemies.keys() {
            Game::practice_in_season(game.data.clone(), seed, id, style, season)?;
            if !practice
                .assets
                .join(format!("battle/characters/{id}.png"))
                .is_file()
            {
                return Err(format!("Missing sprite for {id}"));
            }
        }
        for id in roster(&game.data).iter().filter(|id| id.contains('+')) {
            Game::practice_in_season(game.data.clone(), seed, id, style, season)?;
        }
        println!("{} · {}", style.name().english(), style.hint().english());
        if let Phase::Encounter(enc) = &game.phase {
            println!(
                "{season:?} · {} · {} resolve · {} shield · Reply [{}]",
                enc.enemy,
                enc.initial_resolve,
                enc.enemy_state.shield,
                enc.enemy_plan.join(", ")
            );
            if game.data.battle_profile(game.map_index).course_perk {
                println!("{}", style.perk().english());
            }
            for hint in ht_core::message::battle_pressure(
                enc,
                enc.enemy_plan
                    .iter()
                    .any(|id| game.data.enemy_cards[id].battle.kind.is_attack()),
            ) {
                println!("{}", hint.english());
            }
        }
        println!("Opening hand: {}", game.hand.join(", "));
        println!(
            "Playable opponents: {}",
            roster(&game.data).join(", ")
        );
        return Ok(());
    }
    let state = crate::playtest::state_for(game);
    let student = StudentPlugin(practice.assets.clone());
    let mut app = App::new();
    app.add_plugins(
        DefaultPlugins
            .set(AssetPlugin {
                file_path: practice.assets.to_string_lossy().into_owned(),
                ..default()
            })
            .set(WindowPlugin {
                primary_window: Some(Window {
                    title: "Hostile Takeover · Battle practice".into(),
                    resolution: (1440u32, 900u32).into(),
                    ..default()
                }),
                ..default()
            }),
    )
    .insert_resource(RunChooser::new(&state, practice.assets.join("data")))
    .insert_resource(state)
    .insert_resource(practice)
    .insert_resource(actions)
    .insert_resource(ClearColor(Color::srgb(0.035, 0.03, 0.09)))
    .init_resource::<TravelMotion>()
    .init_resource::<Exploration>()
    .init_resource::<CameraControl>()
    .init_resource::<SaveSession>()
    .configure_sets(
        Update,
        (
            UiStage::Input,
            UiStage::Panels,
            UiStage::Presentation,
            UiStage::Dialogs,
        )
            .chain(),
    )
    .add_plugins((
        GameLocalizationPlugin,
        crate::battle_view::BattlePlugin,
        DicePlugin,
        CardsPlugin,
        student,
    ))
    .add_systems(Startup, setup_practice)
    .add_systems(
        Update,
        (handle_clicks, handle_hover, scroll_panels, shortcuts)
            .chain()
            .in_set(UiStage::Input),
    )
    .add_systems(Update, header.in_set(UiStage::Panels))
    .add_systems(Last, rematch);
    if let Some(path) = screenshot {
        app.insert_resource(DevScreenshot { path, frame: 0 })
            .add_systems(Update, dev_screenshot);
    }
    if app.run().is_success() {
        Ok(())
    } else {
        Err("Battle practice exited with an error".into())
    }
}

/// Everyone to practise against, then the pairs.
fn roster(data: &GameData) -> Vec<String> {
    let pairs = data.pairs.iter().flat_map(|pairs| &pairs.pairs);
    data.enemies
        .keys()
        .cloned()
        .chain(pairs.map(|pair| pair.id()))
        .collect()
}

#[derive(Component)]
struct Status;

fn setup_practice(mut commands: Commands, assets: Res<AssetServer>) {
    commands.spawn((Camera2d, IsDefaultUiCamera));
    let fonts = Fonts {
        regular: assets.load("fonts/DejaVuSans.ttf"),
        bold: assets.load("fonts/DejaVuSans-Bold.ttf"),
    };
    commands.spawn((
        Status,
        Text::default(),
        TextFont::from_font_size(15.).with_font(fonts.bold.clone()),
        TextColor(GOLD),
        GlobalZIndex(20),
        Pickable::IGNORE,
        Node {
            position_type: PositionType::Absolute,
            top: Val::Px(10.),
            left: Val::Px(20.),
            ..default()
        },
    ));
    commands.insert_resource(fonts);
}

fn header(
    practice: Res<Practice>,
    keys: Res<ButtonInput<KeyCode>>,
    muted: Res<crate::battle_sound::Muted>,
    window: Single<&Window>,
    mut compact: Local<bool>,
    mut status: Single<&mut Text, With<Status>>,
) {
    let narrow = window.width() < 1160.;
    if keys.pressed(KeyCode::F1) {
        status.0 = "1–9 Pick  Shift Plan  Enter Play  Space D4  P Pass  Tab Aim  F Flee  R Reload  F7 Sound  F8 Motion  Esc Quit".into();
    } else if practice.is_changed()
        || muted.is_changed()
        || keys.just_released(KeyCode::F1)
        || narrow != *compact
    {
        status.0 = practice.error.clone().unwrap_or_else(|| {
            let shortcuts = if narrow {
                "S Season  D Course  ← → Foe  F1 Help"
            } else {
                "S Season  D Course  ← → Foe  Backspace Replay  N Deal  Shift Plan  F1 Help"
            };
            format!(
                "PRACTICE · {:?} · {} · Seed {}  {shortcuts}{}",
                practice.season,
                practice.style.name().english(),
                practice.seed,
                if muted.0 { "   MUTED" } else { "" }
            )
        });
    }
    *compact = narrow;
}

fn shortcuts(
    keys: Res<ButtonInput<KeyCode>>,
    mut state: ResMut<UiState>,
    mut practice: ResMut<Practice>,
    playback: Res<BattlePlayback>,
    presentation: Res<Presentation>,
    mut browser: ResMut<PileBrowser>,
    mut actions: ResMut<FightActions>,
    mut exit: MessageWriter<AppExit>,
) {
    if playback.rehearsal.is_some() || browser.handle_keys(&keys, &state.game) {
        return;
    }
    if keys.just_pressed(KeyCode::Escape) {
        if state.picked.take().is_none() {
            exit.write(AppExit::Success);
        }
        return;
    }
    if playback.busy()
        || presentation.busy()
        || !matches!(state.game.phase, Phase::Encounter(_))
    {
        return;
    }
    if keys.just_pressed(KeyCode::KeyR) {
        match practice.load() {
            Ok((game, new_actions)) => {
                *actions = new_actions;
                state.replace_run(game);
                practice.error = None;
            }
            Err(error) => {
                error!("{error}");
                practice.error = Some(format!(
                    "Reload failed · {}",
                    error.lines().next().unwrap_or_default()
                ));
            }
        }
        return;
    }
    if keys.just_pressed(KeyCode::KeyS) || keys.just_pressed(KeyCode::KeyD) {
        let styles = DeckStyle::ALL;
        let index = styles.iter().position(|&s| s == practice.style).unwrap();
        let previous = practice.style;
        let season = practice.season;
        if keys.just_pressed(KeyCode::KeyS) {
            practice.season = BattleSeason::ALL[(season.chapter() + 1) % BattleSeason::ALL.len()];
        } else {
            practice.style = styles[(index + 1) % styles.len()];
        }
        match practice.deal(state.data.clone()) {
            Ok(game) => {
                state.replace_run(game);
                practice.error = None;
            }
            Err(error) => {
                practice.style = previous;
                practice.season = season;
                practice.error = Some(error);
            }
        }
        return;
    }
    if keys.just_pressed(KeyCode::ArrowLeft) || keys.just_pressed(KeyCode::ArrowRight) {
        let ids = roster(&state.data);
        let index = ids.iter().position(|id| *id == practice.enemy).unwrap();
        let step = if keys.just_pressed(KeyCode::ArrowLeft) {
            ids.len() - 1
        } else {
            1
        };
        practice.enemy = ids[(index + step) % ids.len()].clone();
    } else if keys.just_pressed(KeyCode::KeyN) {
        practice.seed = practice.seed.wrapping_add(1);
    } else if !keys.just_pressed(KeyCode::Backspace) {
        if let Some(action) = battle_shortcut(&state, &keys) {
            state.dispatch(action);
        }
        return;
    }
    restart(&mut practice, &mut state);
}

fn restart(practice: &mut Practice, state: &mut UiState) {
    let game = practice
        .deal(state.data.clone())
        .expect("opponent from the loaded roster");
    state.replace_run(game);
    practice.error = None;
}

fn rematch(
    mut practice: ResMut<Practice>,
    mut state: ResMut<UiState>,
    playback: Res<BattlePlayback>,
) {
    if !matches!(state.game.phase, Phase::Encounter(_)) && !playback.busy() {
        restart(&mut practice, &mut state);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn practice_app() -> App {
        let practice = Practice {
            assets: PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets"),
            enemy: "bad_professor".into(),
            seed: 1867,
            hand: None,
            style: DeckStyle::Mixed,
            season: BattleSeason::Summer,
            error: None,
        };
        let (game, actions) = practice.load().unwrap();
        let mut app = App::new();
        app.insert_resource(practice)
            .insert_resource(actions)
            .insert_resource(crate::playtest::state_for(game))
            .init_resource::<BattlePlayback>()
            .init_resource::<Presentation>()
            .init_resource::<PileBrowser>()
            .add_systems(Update, shortcuts);
        app
    }

    fn press(app: &mut App, key: KeyCode) {
        let mut keys = ButtonInput::default();
        keys.press(key);
        app.insert_resource(keys).update();
    }

    #[test]
    fn pile_controls_do_not_cycle_opponents_or_play_the_selected_card() {
        let mut app = practice_app();
        app.world_mut().resource_mut::<UiState>().picked = Some(0);
        app.world_mut().resource_mut::<PileBrowser>().open = Some(PileView::Draw);
        let hand = app.world().resource::<UiState>().game.hand.clone();
        for key in [KeyCode::ArrowRight, KeyCode::Enter, KeyCode::Space, KeyCode::Escape] {
            press(&mut app, key);
        }
        assert!(app.world().resource::<PileBrowser>().open.is_none());
        assert_eq!(app.world().resource::<Practice>().enemy, "bad_professor");
        let state = app.world().resource::<UiState>();
        assert_eq!(state.picked, Some(0));
        assert_eq!(state.game.hand, hand);
        assert!(matches!(&state.game.phase, Phase::Encounter(e) if !e.opening_locked));
    }

    #[test]
    fn cycling_seasons_keeps_the_deal_and_replay_tier() {
        let mut app = practice_app();
        let initial = app.world().resource::<UiState>().game.hand.clone();
        for chapter in [1, 2, 3, 0] {
            press(&mut app, KeyCode::KeyS);
            press(&mut app, KeyCode::Backspace);
            let state = app.world().resource::<UiState>();
            assert_eq!(state.game.hand, initial);
            assert_eq!(state.game.map_index, chapter);
            let Phase::Encounter(enc) = &state.game.phase else {
                panic!()
            };
            assert_eq!(enc.season, Some(BattleSeason::ALL[chapter]));
        }
    }

    #[test]
    fn cycling_decks_replays_the_same_opponent_and_seed() {
        let mut app = practice_app();
        for style in [
            DeckStyle::Paperwork,
            DeckStyle::Caffeine,
            DeckStyle::Union,
            DeckStyle::Mixed,
        ] {
            press(&mut app, KeyCode::KeyD);
            let state = app.world().resource::<UiState>();
            let expected =
                Game::practice_with_deck(state.data.clone(), 1867, "bad_professor", style).unwrap();
            assert_eq!(state.game.deck_style, style);
            assert_eq!(state.game.hand, expected.hand);
            assert_eq!(state.game.deck.draw, expected.deck.draw);
            press(&mut app, KeyCode::Backspace);
            assert_eq!(app.world().resource::<UiState>().game.hand, expected.hand);
        }
    }

    #[test]
    fn practice_hand_survives_restarts_and_rejects_bad_ids() {
        let mut app = practice_app();
        let data = app.world().resource::<UiState>().data.clone();
        let ids = "polite_excuse,deep_breath,show_student_card,third_coffee,ask_nicely";
        app.world_mut().resource_mut::<Practice>().hand = Some(ids.into());
        press(&mut app, KeyCode::Backspace);
        let state = app.world().resource::<UiState>();
        assert_eq!(state.game.hand, ids.split(',').collect::<Vec<_>>());
        assert_eq!(
            state.game.deck.draw.len() + state.game.hand.len(),
            data.config.starting_deck.len()
        );
        let mut practice = app.world_mut().resource_mut::<Practice>();
        practice.hand =
            Some("unknown,deep_breath,show_student_card,third_coffee,ask_nicely".into());
        assert!(practice.deal(data).is_err());
    }

    #[test]
    fn replay_restores_the_same_deal_after_playing_and_switching_enemy() {
        let mut app = practice_app();
        let initial = app.world().resource::<UiState>().game.hand.clone();
        press(&mut app, KeyCode::ArrowRight);
        assert_ne!(app.world().resource::<Practice>().enemy, "bad_professor");
        press(&mut app, KeyCode::KeyN);
        let state = app.world().resource::<UiState>();
        assert_eq!(state.game.seed, 1868);
        let deal = state.game.hand.clone();
        assert_ne!(initial, deal);
        press(&mut app, KeyCode::Digit1);
        press(&mut app, KeyCode::Digit1);
        assert_eq!(app.world().resource::<UiState>().picked, Some(0));
        press(&mut app, KeyCode::Enter);
        assert_eq!(
            app.world().resource::<UiState>().game.hand.len(),
            deal.len() - 1
        );
        press(&mut app, KeyCode::Backspace);
        let state = app.world().resource::<UiState>();
        assert_eq!(state.game.hand, deal);
        assert!(
            matches!(&state.game.phase,Phase::Encounter(e) if !e.opening_locked && e.cards_left == 3)
        );
    }

    fn playback_app() -> App {
        use crate::battle_feedback::{capture, present};
        use ht_battle_view::{BattleImpact, FeedbackTheme};
        let mut app = practice_app();
        app.insert_resource(Time::<()>::default())
            .insert_resource(Fonts {
                regular: default(),
                bold: default(),
            })
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<FeedbackTheme>()
            .init_resource::<crate::battle_options::BattleOptions>()
            .init_resource::<Assets<Mesh>>()
            .init_resource::<Assets<Image>>()
            .init_resource::<Assets<StandardMaterial>>()
            .add_message::<PointerPress>()
            .add_message::<BattleImpact>()
            .add_plugins(ht_dice_view::DiceViewPlugin::default())
            .add_systems(
                Update,
                (capture, present_dice)
                    .chain()
                    .after(shortcuts)
                    .before(ht_dice_view::DiceViewSystems),
            )
            .add_systems(
                Update,
                (present, sync_dice).after(ht_dice_view::DiceViewSystems),
            )
            .add_systems(Last, rematch);
        app.world_mut().spawn(Window::default());
        app.update();
        app
    }

    fn advance(app: &mut App, seconds: u64) {
        app.world_mut()
            .resource_mut::<Time>()
            .advance_by(std::time::Duration::from_secs(seconds));
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .clear();
        app.update();
        app.world_mut()
            .resource_mut::<Time>()
            .advance_by(std::time::Duration::ZERO);
    }

    #[test]
    fn victory_waits_after_the_last_hit_then_redeals_the_same_hand() {
        let mut app = playback_app();
        {
            let mut practice = app.world_mut().resource_mut::<Practice>();
            practice.enemy = "politician".into();
            practice.seed = 122;
            practice.hand =
                Some("polite_excuse,cry_a_little,show_student_card,ask_nicely,deep_breath".into());
        }
        app.world_mut()
            .resource_mut::<crate::battle_options::BattleOptions>()
            .timing
            .read_seconds = None;
        press(&mut app, KeyCode::Backspace);
        let initial = app.world().resource::<UiState>().game.hand.clone();
        for _ in 0..3 {
            press(&mut app, KeyCode::Digit1);
            press(&mut app, KeyCode::Enter);
            let playback = app.world().resource::<BattlePlayback>();
            assert!(playback.motion.busy() && playback.ending.is_none());
            advance(&mut app, 3);
            // A finisher can pause on contact even on a very long frame.
            if app.world().resource::<BattlePlayback>().motion.busy() {
                advance(&mut app, 3);
            }
        }
        advance(&mut app, 60);
        let playback = app.world().resource::<BattlePlayback>();
        assert!(playback.hold_hand());
        assert_eq!(
            playback.ending.as_ref().unwrap().winner(),
            Some(ht_battle::Side::Player)
        );
        press(&mut app, KeyCode::Space);
        assert!(!app.world().resource::<BattlePlayback>().busy());
        let state = app.world().resource::<UiState>();
        assert_eq!(state.game.hand, initial);
        assert!(matches!(&state.game.phase, Phase::Encounter(e) if !e.opening_locked));
    }

    #[test]
    fn dice_and_battle_feedback_block_input_until_the_rematch() {
        let mut app = playback_app();
        let initial = app.world().resource::<UiState>().game.hand.clone();
        press(&mut app, KeyCode::Space);
        assert!(app.world().resource::<Presentation>().busy());
        assert!(app.world().resource::<DiceRoller>().busy());
        let roll = app
            .world()
            .resource::<UiState>()
            .game
            .dice_roll
            .as_ref()
            .unwrap();
        assert_eq!(roll.sides, 4);
        let budget = roll.value;
        press(&mut app, KeyCode::Digit1);
        assert!(app.world().resource::<UiState>().picked.is_none());
        advance(&mut app, 3);
        press(&mut app, KeyCode::Enter);
        assert!(!app.world().resource::<Presentation>().busy());
        press(&mut app, KeyCode::Digit1);
        press(&mut app, KeyCode::Enter);
        assert!(app.world().resource::<BattlePlayback>().busy());
        press(&mut app, KeyCode::KeyP);
        assert!(
            matches!(&app.world().resource::<UiState>().game.phase, Phase::Encounter(e) if e.round==1 && e.cards_left==budget-1)
        );
        advance(&mut app, 2);
        press(&mut app, KeyCode::KeyF);
        assert!(matches!(
            app.world().resource::<UiState>().game.phase,
            Phase::Node
        ));
        advance(&mut app, 4);
        let state = app.world().resource::<UiState>();
        assert_eq!(state.game.hand, initial);
        assert!(state.game.dice_roll.is_none());
        assert!(
            matches!(&state.game.phase,Phase::Encounter(e) if e.cards_left==3 && !e.opening_locked)
        );
    }
}
