mod battle;
mod map;
mod ui;

use bevy::picking::{
    hover::Hovered,
    prelude::{PointerButton, PointerPress},
};
use bevy::prelude::*;
use ht_battle_view::{BattleAction, BattleInputSystems, BattleViewPlugin, BattleViewSystems};
use ht_core::{GameData, game::{DeckStyle, Nationality}};
use ht_dice_view::{DiceViewPlugin, DiceViewSystems};
use crate::dice_presentation::{Presentation, RouteRoll, present_dice, sync_dice};
use ht_map_view::{MapViewPlugin, MapViewSystems};
use ht_routes::{Phase, ROUTES, Run};
use std::{path::Path, sync::Arc};

pub fn run(data: Arc<GameData>, seed: u64, assets: &Path, deck_style: DeckStyle) -> Result<(), String> {
    let city = map::RouteCity::load(&data)?;
    let exit = App::new()
        .add_plugins(
            DefaultPlugins
                .set(AssetPlugin {
                    file_path: assets.to_string_lossy().into_owned(),
                    ..default()
                })
                .set(TaskPoolPlugin {
                    task_pool_options: crate::frame_pacing::task_pools(),
                })
                .set(WindowPlugin {
                    primary_window: Some(Window {
                        title: "Hostile Takeover · Routes".into(),
                        resolution: (1280u32, 800u32).into(),
                        resize_constraints: bevy::window::WindowResizeConstraints {
                            min_width: 900.,
                            min_height: 690.,
                            ..default()
                        },
                        ..default()
                    }),
                    ..default()
                }),
        )
        .add_plugins((
            MapViewPlugin,
            BattleViewPlugin,
            DiceViewPlugin::default(),
            crate::localization::GameLocalizationPlugin,
        ))
        .add_plugins(crate::student_look::StudentPlugin(assets.to_path_buf()))
        .init_resource::<Presentation>()
        .init_resource::<RouteRoll>()
        .insert_resource(city)
        .insert_resource(Session {
            data,
            seed,
            screen: Screen::Country,
            country: Nationality::Avelune,
            deck_style,
            revision: 1,
            recent: Vec::new(),
            study_selection: 0,
        })
        .init_resource::<map::Journey>()
        .init_resource::<crate::battle_feedback::BattlePlayback>()
        .add_plugins(crate::battle_poses::ShowcasePlugin)
        .init_resource::<ht_cards_view::animation::CardPoses>()
        .add_systems(Update, crate::card_gallery::animate.after(ui::render))
        .add_systems(
            Update,
            (battle::hover_cards, ht_cards_view::animation::animate_cards)
                .chain()
                .after(ui::render),
        )
        .insert_resource(ClearColor(Color::srgb(0.03, 0.045, 0.065)))
        .add_systems(Startup, (ui::load_fonts, map::setup_minimap))
        .add_systems(Update, crate::places::scroll_panels)
        .add_systems(
            PostUpdate,
            map::labels
                .after(bevy::transform::TransformSystems::Propagate)
                .after(bevy::camera::CameraUpdateSystems)
                .before(MapViewSystems::Labels),
        )
        .add_systems(
            Update,
            (
                input
                    .after(BattleInputSystems)
                    .before(MapViewSystems::LoadCity),
                map::city_source.before(MapViewSystems::LoadCity),
                map::pointer.after(input).before(battle::advance).before(MapViewSystems::Pointer),
                map::click
                    .after(MapViewSystems::Pointer)
                    .before(MapViewSystems::GlideZoom),
                (map::walk, map::scene, map::minimap)
                    .chain()
                    .after(map::click)
                    .before(MapViewSystems::DriveCamera),
                battle::advance
                    .after(input)
                    .before(ui::render)
                    .before(battle::describe),
                ui::render
                    .after(map::click)
                    .before(BattleViewSystems),
                present_dice.after(input).before(DiceViewSystems),
                sync_dice.after(DiceViewSystems),
                battle::describe.after(DiceViewSystems).before(BattleViewSystems),
            ),
        )
        .run();
    if exit.is_success() {
        Ok(())
    } else {
        Err("The route window closed with an error.".into())
    }
}

#[derive(Resource)]
struct Session {
    data: Arc<GameData>,
    seed: u64,
    screen: Screen,
    country: Nationality,
    deck_style: DeckStyle,
    revision: u64,
    recent: Vec<String>,
    study_selection: usize,
}

enum Screen {
    Country,
    Choose { country: Nationality },
    Play(Box<Run>),
}

impl Session {
    fn options(&self) -> Vec<(usize, ht_routes::Stop)> {
        let (visited, route) = match &self.screen {
            Screen::Choose { .. } => (0, None),
            Screen::Play(run) if matches!(run.phase, Phase::Travel) => {
                (run.visited, Some(run.route))
            }
            _ => return Vec::new(),
        };
        let mut options = Vec::new();
        for (index, candidate) in ROUTES.iter().enumerate() {
            if route.is_some_and(|route| {
                !route.stops[..visited]
                    .iter()
                    .zip(&candidate.stops)
                    .all(|(a, b)| a.name == b.name)
            }) {
                continue;
            }
            if let Some(stop) = candidate.stops.get(visited)
                && !options
                    .iter()
                    .any(|(_, other): &(usize, ht_routes::Stop)| other.name == stop.name)
            {
                options.push((index, *stop));
            }
        }
        options
    }

    fn play(&self) -> Option<&Run> {
        match &self.screen {
            Screen::Play(run) => Some(run),
            _ => None,
        }
    }

    fn apply(&mut self, action: Action) {
        if let Action::Walk(index) = action
            && !self.options().iter().any(|(option, _)| *option == index)
        {
            return;
        }
        let changed = match (&mut self.screen, action) {
            (Screen::Country, Action::Country(country)) => {
                self.country = country;
                true
            }
            (Screen::Country, Action::Deck(style)) => {
                self.deck_style = style;
                true
            }
            (Screen::Country, Action::Start) => {
                self.recent.clear();
                self.screen = Screen::Choose {
                    country: self.country,
                };
                true
            }
            (Screen::Choose { country }, Action::Walk(index)) => {
                match Run::with_deck(
                    self.data.clone(), &ROUTES[index], *country, self.seed, self.deck_style,
                ) {
                    Ok(mut run) => {
                        run.advance();
                        self.recent = std::mem::take(&mut run.log);
                        self.screen = Screen::Play(Box::new(run));
                    }
                    Err(error) => self.recent = vec![error],
                }
                true
            }
            (Screen::Choose { .. }, Action::Menu) | (Screen::Play(_), Action::Menu) => {
                self.study_selection = 0;
                self.screen = Screen::Country;
                self.recent.clear();
                true
            }
            (Screen::Play(run), action) => {
                let accepted = match (&run.phase, action) {
                    (Phase::Travel, Action::Walk(index)) => {
                        run.route = &ROUTES[index];
                        run.advance();
                        true
                    }
                    (Phase::Travel, Action::Rest) => run.rest(),
                    (Phase::Housing(shelter), Action::Housing(true)) => {
                        run.try_housing(*shelter);
                        true
                    }
                    (Phase::Housing(_), Action::Housing(false)) => {
                        run.skip_housing();
                        true
                    }
                    (Phase::Study, Action::InspectStudy(index)) if index < run.study_options().len() => {
                        let changed = self.study_selection != index;
                        self.study_selection = index;
                        changed
                    }
                    (Phase::Study, Action::Study(index)) => {
                        let option = if index == 0 {
                            None
                        } else {
                            let Some(id) = run.study_options().into_iter().nth(index - 1) else {
                                return;
                            };
                            Some(id)
                        };
                        run.study(option);
                        self.study_selection = 0;
                        true
                    }
                    (Phase::Battle(battle), Action::Roll) if !battle.fight.opening_locked => {
                        run.roll().is_ok()
                    }
                    (Phase::Battle(_), Action::Pass) => {
                        run.pass();
                        true
                    }
                    (Phase::Battle(battle), Action::Card(index)) if battle.fight.cards_left > 0 => {
                        let played = run.play_card(index).is_ok();
                        if played
                            && matches!(&run.phase, Phase::Battle(next) if next.fight.cards_left == 0)
                        {
                            let mut player = std::mem::take(&mut run.last_plays);
                            run.pass();
                            player.append(&mut run.last_plays);
                            run.last_plays = player;
                        }
                        played
                    }
                    _ => false,
                };
                if !run.log.is_empty() {
                    self.recent = std::mem::take(&mut run.log);
                }
                accepted
            }
            _ => false,
        };
        if changed {
            self.revision += 1;
        }
    }
}

#[derive(Clone, Copy)]
enum Action {
    Country(Nationality),
    Deck(DeckStyle),
    Walk(usize),
    Start,
    Menu,
    Rest,
    Housing(bool),
    Study(usize),
    InspectStudy(usize),
    Roll,
    Pass,
    Card(usize),
}

#[derive(Component)]
struct ActionButton {
    action: Action,
    revision: u64,
}

fn input(
    options: Res<crate::battle_options::BattleOptions>,
    mut session: ResMut<Session>,
    journey: Res<map::Journey>,
    buttons: Query<&ActionButton>,
    country_buttons: Query<&crate::run_chooser::RunAction>,
    parents: Query<&ChildOf>,
    mut hover: Query<(&Hovered, &mut BorderColor), (With<ActionButton>, Changed<Hovered>)>,
    mut clicks: MessageReader<PointerPress>,
    keys: Res<ButtonInput<KeyCode>>,
    mut battle: MessageReader<BattleAction>,
    presentation: Res<Presentation>,
    mut dice: ResMut<RouteRoll>,
    mut playback: ResMut<crate::battle_feedback::BattlePlayback>,
) {
    // A skipped reader can replay a click from the closing frame on the next turn.
    if presentation.busy() || options.block_input || playback.rehearsal.is_some() {
        clicks.clear();
        battle.clear();
        return;
    }
    let mut action = None;
    for (state, mut border) in &mut hover {
        *border = BorderColor::all(if state.get() { ui::GOLD } else { ui::BORDER });
    }
    for click in clicks
        .read()
        .filter(|click| click.button == PointerButton::Primary)
    {
        if let Some(button) = std::iter::successors(Some(click.entity), |entity| {
            parents.get(*entity).ok().map(ChildOf::parent)
        })
        .find_map(|entity| buttons.get(entity).ok())
            && button.revision == session.revision
        {
            action = Some(button.action);
        } else if matches!(session.screen, Screen::Country) {
            let mut entity = click.entity;
            loop {
                use crate::run_chooser::RunAction;
                if let Ok(button) = country_buttons.get(entity) {
                    action = match button {
                        RunAction::Nationality(country) => Some(Action::Country(*country)),
                        RunAction::Deck(style) => Some(Action::Deck(*style)),
                        RunAction::Start => Some(Action::Start),
                        _ => action,
                    };
                    break;
                }
                let Ok(parent) = parents.get(entity) else {
                    break;
                };
                entity = parent.parent();
            }
        }
    }
    for event in battle.read() {
        if event.revision == session.revision {
            action = match event.action {
                0 => Some(Action::Roll),
                1 => Some(Action::Pass),
                _ => action,
            };
        }
    }
    if action.is_none() {
        action = session.play().and_then(|run| match &run.phase {
            Phase::Study if keys.get_just_pressed().next().is_some() => {
                let count = run.study_options().len();
                let selected = session.study_selection;
                crate::card_gallery::navigation(&keys, selected, count)
                    .map(Action::InspectStudy)
                    .or_else(|| {
                        if selected < count && keys.just_pressed(KeyCode::Enter) {
                            Some(Action::Study(selected + 1))
                        } else if keys.just_pressed(KeyCode::KeyB) {
                            Some(Action::Study(0))
                        } else {
                            None
                        }
                    })
            }
            Phase::Travel if keys.just_pressed(KeyCode::KeyR) => Some(Action::Rest),
            Phase::Battle(_) if keys.just_pressed(KeyCode::Enter) => Some(Action::Pass),
            Phase::Battle(_) if keys.just_pressed(KeyCode::KeyR) || keys.just_pressed(KeyCode::Space) => Some(Action::Roll),
            _ => None,
        });
    }
    if let Some(action) = action.filter(|_| !journey.busy() && !playback.busy()) {
        let previous = session.revision;
        session.apply(action);
        if session.revision != previous {
            if matches!(action, Action::Pass | Action::Card(_))
                && let Screen::Play(run) = &mut session.screen
            {
                for (id, play) in run.last_plays.drain(..) {
                    playback.motion.push(&id, play, &run.data, |m| m.english());
                }
            }
            if matches!(action, Action::Roll)
                && let Some(Phase::Battle(battle)) = session.play().map(|run| &run.phase)
            {
                let value = battle.fight.cards_left;
                dice.0 = Some(ht_core::game::DiceRoll {
                    sequence: session.revision,
                    sides: 4,
                    value,
                    explanation: ht_core::message::msg("discourse-roll").arg("count", value),
                });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn first_battle() -> Session {
        let mut session = Session {
            data: Arc::new(
                GameData::load(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/data")).unwrap(),
            ),
            seed: 2,
            screen: Screen::Country,
            country: Nationality::Avelune,
            deck_style: DeckStyle::Mixed,
            revision: 1,
            recent: Vec::new(),
            study_selection: 0,
        };
        session.apply(Action::Start);
        session.apply(Action::Walk(0));
        session.apply(Action::Housing(true));
        session
    }

    fn battle_app(session: Session) -> App {
        use ht_battle_view::{BattleDialog, BattleImpact, BattleView, FeedbackTheme, ReducedMotion};
        let mut app = App::new();
        app.insert_resource(session)
            .insert_resource(ui::RouteFonts { regular: default(), bold: default() })
            .insert_resource(Time::<()>::default())
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<map::Journey>()
            .init_resource::<Presentation>()
            .init_resource::<RouteRoll>()
            .init_resource::<crate::battle_options::BattleOptions>()
            .init_resource::<crate::battle_feedback::BattlePlayback>()
            .init_resource::<BattleDialog>()
            .init_resource::<BattleView>()
            .init_resource::<FeedbackTheme>()
            .init_resource::<Assets<Mesh>>()
            .init_resource::<Assets<Image>>()
            .init_resource::<Assets<StandardMaterial>>()
            .add_message::<PointerPress>()
            .add_message::<BattleAction>()
            .add_message::<BattleImpact>()
            .init_resource::<ReducedMotion>()
            .add_plugins(DiceViewPlugin::default())
            .add_systems(Update, (
                present_dice.after(input).before(DiceViewSystems),
                sync_dice.after(DiceViewSystems),
                input,
                battle::advance.after(input),
                battle::describe.after(DiceViewSystems).after(battle::advance),
                crate::battle_ending::confirm.before(input),
                crate::battle_ending::show.after(battle::describe),
            ));
        app.world_mut().spawn(Window::default());
        app
    }

    #[test]
    fn study_only_spends_a_turn_when_the_preview_is_accepted() {
        let mut session = first_battle();
        let Screen::Play(run) = &mut session.screen else { unreachable!() };
        run.phase = Phase::Study;
        let id = run.study_options()[1].clone();
        let projected = run.study_card(&id);
        let turn = run.turns;
        session.apply(Action::InspectStudy(usize::MAX));
        assert_eq!(session.study_selection, 0);
        let mut app = battle_app(session);
        let press = |app: &mut App, key| {
            let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
            keys.reset_all();
            keys.press(key);
            app.update();
        };
        press(&mut app, KeyCode::Digit2);
        let session = app.world().resource::<Session>();
        assert_eq!(session.study_selection, 1);
        let run = session.play().unwrap();
        assert_eq!(run.turns, turn);
        assert_eq!(run.card(&id).power + 1, projected.power);
        press(&mut app, KeyCode::Enter);
        let session = app.world().resource::<Session>();
        assert_eq!(session.study_selection, 0);
        let run = session.play().unwrap();
        assert_eq!(run.turns, turn + 1);
        assert_eq!(run.card(&id).power, projected.power);
        assert!(matches!(run.phase, Phase::Travel));
    }

    #[test]
    fn boss_preparation_matches_the_preview_and_preserves_cards() {
        let mut session = first_battle();
        let Screen::Play(run) = &mut session.screen else { unreachable!() };
        run.phase = Phase::Study;
        let id = run.study_options()[0].clone();
        let before = run.card(&id).power;
        let turn = run.turns;
        let (_, expected) = run.study_shield();
        let mut app = battle_app(session);
        app.world_mut().resource_mut::<ButtonInput<KeyCode>>().press(KeyCode::KeyB);
        app.update();
        let run = app.world().resource::<Session>().play().unwrap();
        assert_eq!(run.turns, turn + 1);
        assert_eq!(run.study_shield().0, expected);
        assert_eq!(run.card(&id).power, before);
    }

    #[test]
    fn route_verdict_keeps_the_stage_until_click_and_cannot_replay_the_last_card() {
        use crate::battle_ending::Verdict;
        use crate::battle_feedback::BattlePlayback;
        use ht_battle_view::{BattleDialog, BattleView};
        let mut session = first_battle();
        let revision = session.revision;
        let Screen::Play(run) = &mut session.screen else { unreachable!() };
        let Phase::Battle(battle) = &mut run.phase else { unreachable!() };
        battle.fight.resolve = 1;
        battle.hand[0] = "ask_nicely".into();
        let mut app = battle_app(session);
        app.update();
        let card = app.world_mut().spawn(ActionButton { action: Action::Card(0), revision }).id();
        app.world_mut().write_message(crate::input::test_press(card));
        app.update();
        assert!(matches!(app.world().resource::<Session>().play().unwrap().phase, Phase::Travel));
        assert!(app.world().resource::<BattlePlayback>().motion.busy());
        assert!(app.world().resource::<BattlePlayback>().ending.is_none());

        // The player has earned the couch, but the last hit still plays first.
        for _ in 0..2 {
            app.world_mut().resource_mut::<Time>().advance_by(std::time::Duration::from_secs(2));
            app.update();
            if app.world().resource::<BattlePlayback>().ending.is_some() {
                break;
            }
        }
        let ending = app.world().resource::<BattlePlayback>().ending.as_ref().unwrap();
        assert_eq!(ending.winner(), Some(ht_battle::Side::Player));
        assert!(app.world().resource::<BattleDialog>().0.is_none());
        assert!(app.world().resource::<BattleView>().stage.is_some());
        let verdict = ht_core::message::msg("verdict-flatmate-won").english();
        assert!(app.world_mut().query::<&Text>().iter(app.world()).any(|t| t.0 == verdict));
        let panel = app.world_mut().query_filtered::<Entity, With<Verdict>>().single(app.world()).unwrap();
        app.world_mut().write_message(crate::input::test_press(panel));
        app.world_mut().resource_mut::<Time>().advance_by(std::time::Duration::ZERO);
        app.update();
        assert!(!app.world().resource::<BattlePlayback>().busy());
        assert!(app.world().resource::<BattleView>().stage.is_none());
        assert!(app.world().get_entity(panel).is_err());
        let session = app.world().resource::<Session>();
        assert_eq!(session.revision, revision + 1);
        assert_eq!(session.play().unwrap().rest_place().name, "Bonnevoie couch");
    }

    #[test]
    fn opening_roll_hides_the_budget_and_consumes_both_advance_keys() {
        use ht_battle_view::BattleDialog;
        let session = first_battle();
        let revision = session.revision;
        let mut app = battle_app(session);
        let tick = |app: &mut App, key: Option<KeyCode>, seconds| {
            let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
            keys.reset_all();
            if let Some(key) = key {
                keys.press(key);
            }
            app.world_mut().resource_mut::<Time>()
                .advance_by(std::time::Duration::from_secs(seconds));
            app.update();
            app.world().resource::<BattleDialog>().0.clone().unwrap()
        };
        app.world_mut()
            .resource_mut::<crate::battle_options::BattleOptions>()
            .timing.speed_percent = 50;
        let open = tick(&mut app, None, 0);
        assert!(open.controls[0].hint.as_ref().unwrap().contains("50%"));
        let rolling = tick(&mut app, Some(KeyCode::Space), 0);
        let value = app.world().resource::<RouteRoll>().0.as_ref().unwrap().value;
        assert!(rolling.controls.is_empty());
        assert_eq!(rolling.scene.unwrap().actions, 3);
        assert_eq!(tick(&mut app, None, 1).scene.unwrap().budget, "3 actions");
        assert!(!app.world().resource::<ht_dice_view::DiceRoller>().revealed());
        let landed = tick(&mut app, Some(KeyCode::Enter), 0);
        assert!(app.world().resource::<Presentation>().busy());
        assert_eq!(landed.scene.unwrap().actions, value);
        assert!(tick(&mut app, None, 4).controls.is_empty());
        let closed = tick(&mut app, Some(KeyCode::Enter), 0);
        assert!(!app.world().resource::<Presentation>().busy());
        assert_eq!(closed.controls.len(), 1);
        assert_eq!(app.world().resource::<Session>().revision, revision + 1);

        // A later fight can roll again. With reduced motion, the first
        // displayed frame already shows the result and waits for a click.
        let mut next = first_battle();
        next.revision = revision + 2;
        app.insert_resource(next)
            .insert_resource(ht_battle_view::ReducedMotion(true));
        tick(&mut app, Some(KeyCode::KeyR), 0);
        assert!(app.world().resource::<ht_dice_view::DiceRoller>().revealed());
        let button = app.world_mut()
            .query_filtered::<Entity, With<crate::dice_presentation::DiceAdvance>>()
            .single(app.world())
            .unwrap();
        app.world_mut().write_message(crate::input::test_press(button));
        tick(&mut app, None, 0);
        assert!(!app.world().resource::<Presentation>().busy());
        assert_eq!(app.world().resource::<Session>().revision, revision + 3);
    }

    #[test]
    fn options_and_manual_replies_keep_route_controls_separate() {
        use crate::battle_feedback::BattlePlayback;
        use crate::battle_options::{BattleOptions, BattleOptionsPlugin};
        use crate::enemy_card::ReplyCard;
        use KeyCode::*;
        use ht_battle_view::{
            BattleDialog, BattleImpact, BattleView, FeedbackTheme, ReducedMotion,
        };

        let session = first_battle();
        let Phase::Battle(battle) = &session.play().unwrap().phase else {
            panic!("expected the Bonnevoie couch negotiation");
        };
        assert_eq!(battle.intents.len(), 3);
        let first = session.play().unwrap().card(&battle.hand[0]);
        let hint = crate::battle_combo::follow_ups(&battle.fight, &[first], &[]).remove(0);
        let revision = session.revision;
        let path =
            std::env::temp_dir().join(format!("ht-route-options-{}.json", std::process::id()));
        std::fs::write(&path, r#"{"speed_percent":50,"read_seconds":5}"#).unwrap();

        let mut app = App::new();
        app.add_plugins((
            bevy::app::TaskPoolPlugin::default(),
            AssetPlugin::default(),
            BattleOptionsPlugin(path.clone()),
        ))
        .insert_resource(session)
        .insert_resource(ui::RouteFonts {
            regular: default(),
            bold: default(),
        })
        .init_asset::<Image>()
        .init_resource::<Time>()
        .init_resource::<ButtonInput<KeyCode>>()
        .init_resource::<map::Journey>()
        .init_resource::<Presentation>()
        .init_resource::<RouteRoll>()
        .init_resource::<ht_dice_view::DiceRoller>()
        .init_resource::<BattlePlayback>()
        .init_resource::<BattleDialog>()
        .init_resource::<BattleView>()
        .init_resource::<FeedbackTheme>()
        .init_resource::<ReducedMotion>()
        .add_message::<PointerPress>()
        .add_message::<BattleAction>()
        .add_message::<BattleImpact>()
        .add_systems(
            Update,
            (
                input.after(BattleInputSystems),
                battle::advance,
                battle::describe.before(BattleViewSystems),
            )
                .chain(),
        )
        .add_systems(Update, crate::enemy_card::show.after(BattleViewSystems));
        app.world_mut().spawn(Window::default());
        let tick = |app: &mut App, seconds: f32, key: Option<KeyCode>| {
            app.world_mut()
                .resource_mut::<Time>()
                .advance_by(std::time::Duration::from_secs_f32(seconds));
            let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
            keys.reset_all();
            if let Some(key) = key {
                keys.press(key);
            }
            app.update();
        };
        tick(&mut app, 0., None);
        let options = app.world().resource::<BattleOptions>();
        assert_eq!(options.timing.rate(), 0.5);
        assert_eq!(options.timing.read_seconds, Some(5));
        tick(&mut app, 0., Some(F6));
        tick(&mut app, 0., Some(ArrowUp));
        assert!(
            app.world()
                .resource::<BattleOptions>()
                .timing
                .read_seconds
                .is_none()
        );
        std::fs::remove_file(path).unwrap();

        // Enter closes the dialog. A coincident click on the hand must not be
        // buffered and played on the next frame.
        let card = app
            .world_mut()
            .spawn((
                ActionButton {
                    action: Action::Card(0),
                    revision,
                },
                crate::battle_combo::slot(hint, 0, first, false),
            ))
            .id();
        app.world_mut()
            .write_message(crate::input::test_press(card));
        tick(&mut app, 0., Some(Enter));
        tick(&mut app, 0., None);
        assert!(!app.world().resource::<BattleOptions>().open);
        assert_eq!(app.world().resource::<Session>().revision, revision);

        // Routes normally plays on a single click. A rehearsal must consume it
        // even if Shift is released on the very next frame.
        app.world_mut()
            .write_message(crate::input::test_press(card));
        tick(&mut app, 0., Some(ShiftLeft));
        let playback = app.world().resource::<BattlePlayback>();
        assert_eq!(playback.rehearsal.as_ref().unwrap().number(0), Some(1));
        tick(&mut app, 0., None);
        assert!(app.world().resource::<BattlePlayback>().rehearsal.is_none());
        assert_eq!(app.world().resource::<Session>().revision, revision);
        tick(&mut app, 0., Some(Enter));
        assert_eq!(app.world().resource::<Session>().revision, revision + 1);

        // Space during flight, or with the dialog open, cannot acknowledge a card.
        let face = |app: &App| {
            app.world()
                .resource::<BattlePlayback>()
                .motion
                .active()
                .unwrap()
                .reply
                .as_ref()
                .map(|f| (f.age, f.waiting()))
        };
        tick(&mut app, 0.2, Some(Space));
        let before = face(&app).unwrap();
        assert!((before.0 - 0.1).abs() < 0.001 && !before.1);
        tick(&mut app, 8., Some(F6));
        assert_eq!(face(&app), Some(before));
        tick(&mut app, 1., Some(Escape));
        let centered = Some((crate::enemy_card::DEAL, true));
        assert_eq!(face(&app), centered);
        tick(&mut app, 30., None);
        assert_eq!(face(&app), centered);
        tick(&mut app, 0., Some(F6));
        tick(&mut app, 1., Some(Space));
        tick(&mut app, 1., Some(Enter));
        assert_eq!(face(&app), centered);

        let shown = app
            .world_mut()
            .query_filtered::<Entity, With<ReplyCard>>()
            .single(app.world())
            .unwrap();
        app.world_mut()
            .write_message(crate::input::test_press(shown));
        tick(&mut app, 0.4, None);
        assert_eq!(face(&app), None);
        tick(&mut app, 3., None);
        tick(&mut app, 30., None);
        assert_eq!(face(&app), centered);
        tick(&mut app, 0.4, Some(Space));
        assert_eq!(face(&app), None);

        // A held Space must leave the following card suspended until a fresh press.
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .clear();
        app.world_mut()
            .resource_mut::<Time>()
            .advance_by(std::time::Duration::from_secs(8));
        app.update();
        app.update();
        assert_eq!(face(&app), centered);
        tick(&mut app, 0.4, Some(Space));
        tick(&mut app, 3., None);
        assert!(!app.world().resource::<BattlePlayback>().busy());
        assert_eq!(app.world().resource::<Session>().revision, revision + 1);
    }

    #[test]
    fn automatic_pass_keeps_the_final_card_before_the_reply() {
        let data = Arc::new(
            GameData::load(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/data")).unwrap(),
        );
        let mut run = Run::new(data.clone(), &ROUTES[0], Nationality::Avelune, 42).unwrap();
        run.visited = 1;
        run.advance();
        let Phase::Battle(battle) = &mut run.phase else {
            panic!("expected the café mini-job")
        };
        battle.fight.cards_left = 1;
        battle.fight.resolve = 20;
        let mut session = Session {
            data,
            seed: 42,
            screen: Screen::Play(Box::new(run)),
            country: Nationality::Avelune,
            deck_style: DeckStyle::Mixed,
            revision: 1,
            recent: Vec::new(),
            study_selection: 0,
        };
        session.apply(Action::Card(0));
        let plays = &session.play().unwrap().last_plays;
        assert!(plays.len() > 1);
        for (id, play) in &plays[1..] {
            let card = &session.data.enemy_cards[id];
            assert_eq!(play.card, card.battle);
            assert!(!card.text.is_empty());
        }
        assert_eq!(plays[0].1.side, ht_battle::Side::Player);
        assert!(
            plays[1..]
                .iter()
                .all(|(_, play)| play.side == ht_battle::Side::Enemy)
        );
        assert_eq!(plays[0].1.after.resolve, plays[1].1.before.resolve);
        assert_eq!(
            plays[0].1.after.player_state.shield,
            plays[1].1.before.player_state.shield
        );
    }

    #[test]
    fn deck_choice_carries_through_the_first_walk() {
        let data =
            GameData::load(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/data")).unwrap();
        let mut session = Session {
            data: Arc::new(data),
            seed: 42,
            screen: Screen::Country,
            country: Nationality::Avelune,
            deck_style: DeckStyle::Mixed,
            revision: 1,
            recent: Vec::new(),
            study_selection: 0,
        };
        session.apply(Action::Deck(DeckStyle::Caffeine));
        session.apply(Action::Start);
        session.apply(Action::Walk(1));
        let cards = session.play().unwrap().study_options();
        assert!(cards.iter().any(|id| id == "energy_drink"));
        assert!(!cards.iter().any(|id| id == "mothers_sacrifice"));
    }

    #[test]
    fn shared_first_stop_keeps_both_authored_continuations_available() {
        let data =
            GameData::load(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/data")).unwrap();
        let mut session = Session {
            data: Arc::new(data),
            seed: 42,
            screen: Screen::Choose {
                country: Nationality::Avelune,
            },
            country: Nationality::Avelune,
            deck_style: DeckStyle::Mixed,
            revision: 1,
            recent: Vec::new(),
            study_selection: 0,
        };
        let initial: Vec<_> = session
            .options()
            .into_iter()
            .map(|(index, _)| index)
            .collect();
        assert_eq!(initial, [0, 1, 3]);
        session.apply(Action::Walk(1));
        assert_eq!(session.play().unwrap().visited, 1);
        let after_floor: Vec<_> = session
            .options()
            .into_iter()
            .map(|(index, _)| index)
            .collect();
        assert_eq!(after_floor, [1, 2]);
        session.apply(Action::Walk(0));
        assert_eq!(session.play().unwrap().visited, 1);
        session.apply(Action::Walk(2));
        let run = session.play().unwrap();
        assert_eq!(run.visited, 2);
        assert!(std::ptr::eq(run.route, &ROUTES[2]));
    }
}
