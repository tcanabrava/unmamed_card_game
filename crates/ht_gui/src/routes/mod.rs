mod battle;
mod map;
mod ui;

use bevy::picking::{
    hover::Hovered,
    prelude::{PointerButton, PointerPress},
};
use bevy::prelude::*;
use ht_battle_view::{BattleAction, BattleInputSystems, BattleViewPlugin, BattleViewSystems};
use ht_core::{GameData, game::Nationality};
use ht_dice_view::{DiceRoller, DiceViewPlugin};
use ht_map_view::{MapViewPlugin, MapViewSystems};
use ht_routes::{Phase, ROUTES, Route, Run};
use std::{path::Path, sync::Arc};

pub fn run(data: Arc<GameData>, seed: u64, assets: &Path) -> Result<(), String> {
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
        .insert_resource(city)
        .insert_resource(Session {
            data,
            seed,
            screen: Screen::Country,
            country: Nationality::Avelune,
            revision: 1,
            recent: Vec::new(),
        })
        .add_systems(Startup, ui::load_fonts)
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
                map::pointer.before(MapViewSystems::Pointer),
                map::click
                    .after(MapViewSystems::Pointer)
                    .before(MapViewSystems::GlideZoom),
                map::scene
                    .after(map::click)
                    .before(MapViewSystems::DriveCamera),
                (ui::render, battle::describe)
                    .after(map::click)
                    .before(BattleViewSystems),
                battle::show_roll.after(input),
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
    revision: u64,
    recent: Vec<String>,
}

enum Screen {
    Country,
    Choose {
        country: Nationality,
        preview: usize,
    },
    Play(Box<Run>),
}

impl Session {
    fn preview(&self) -> Option<&'static Route> {
        match &self.screen {
            Screen::Country => None,
            Screen::Choose { preview, .. } => Some(&ROUTES[*preview]),
            Screen::Play(run) => Some(run.route),
        }
    }

    fn play(&self) -> Option<&Run> {
        match &self.screen {
            Screen::Play(run) => Some(run),
            _ => None,
        }
    }

    fn apply(&mut self, action: Action) {
        let changed = match (&mut self.screen, action) {
            (Screen::Country, Action::Country(country)) => {
                self.country = country;
                true
            }
            (Screen::Country, Action::Start) => {
                self.recent.clear();
                self.screen = Screen::Choose {
                    country: self.country,
                    preview: 0,
                };
                true
            }
            (Screen::Choose { preview, .. }, Action::Preview(index)) if *preview != index => {
                *preview = index;
                true
            }
            (Screen::Choose { country, preview }, Action::Start) => {
                match Run::new(self.data.clone(), &ROUTES[*preview], *country, self.seed) {
                    Ok(run) => self.screen = Screen::Play(Box::new(run)),
                    Err(error) => self.recent = vec![error],
                }
                true
            }
            (Screen::Choose { .. }, Action::Menu) | (Screen::Play(_), Action::Menu) => {
                self.screen = Screen::Country;
                self.recent.clear();
                true
            }
            (Screen::Play(run), action) => {
                let accepted = match (&run.phase, action) {
                    (Phase::Travel, Action::Advance) => {
                        run.advance();
                        true
                    }
                    (Phase::Travel, Action::Rest) => {
                        run.rest();
                        true
                    }
                    (Phase::Housing(shelter), Action::Housing(true)) => {
                        run.try_housing(*shelter);
                        true
                    }
                    (Phase::Housing(_), Action::Housing(false)) => {
                        run.skip_housing();
                        true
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
                        true
                    }
                    (Phase::Battle(battle), Action::Roll) if !battle.fight.rolled => {
                        run.roll().is_ok()
                    }
                    (Phase::Battle(battle), Action::Pass) if battle.fight.rolled => {
                        run.pass();
                        true
                    }
                    (Phase::Battle(battle), Action::Card(index)) if battle.fight.cards_left > 0 => {
                        let played = run.play_card(index).is_ok();
                        if played
                            && matches!(&run.phase, Phase::Battle(next) if next.fight.cards_left == 0)
                        {
                            run.pass();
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
    Preview(usize),
    Start,
    Menu,
    Advance,
    Rest,
    Housing(bool),
    Study(usize),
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
    mut session: ResMut<Session>,
    buttons: Query<&ActionButton>,
    country_buttons: Query<&crate::run_chooser::RunAction>,
    parents: Query<&ChildOf>,
    mut hover: Query<(&Hovered, &mut BorderColor), (With<ActionButton>, Changed<Hovered>)>,
    mut clicks: MessageReader<PointerPress>,
    keys: Res<ButtonInput<KeyCode>>,
    mut battle: MessageReader<BattleAction>,
    mut dice: ResMut<DiceRoller>,
) {
    let mut action = None;
    for (state, mut border) in &mut hover {
        *border = BorderColor::all(if state.get() { ui::GOLD } else { ui::BORDER });
    }
    for click in clicks
        .read()
        .filter(|click| click.button == PointerButton::Primary)
    {
        if let Ok(button) = buttons.get(click.entity)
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
        action = match session.play().map(|run| &run.phase) {
            Some(Phase::Travel) if keys.just_pressed(KeyCode::Enter) => Some(Action::Advance),
            Some(Phase::Travel) if keys.just_pressed(KeyCode::KeyR) => Some(Action::Rest),
            Some(Phase::Battle(battle)) if keys.just_pressed(KeyCode::Enter) => {
                Some(if battle.fight.rolled {
                    Action::Pass
                } else {
                    Action::Roll
                })
            }
            _ => None,
        };
    }
    if let Some(action) = action {
        let previous = session.revision;
        session.apply(action);
        if session.revision != previous {
            if matches!(action, Action::Roll)
                && let Some(Phase::Battle(battle)) = session.play().map(|run| &run.phase)
            {
                dice.start(4, battle.fight.cards_left);
            } else if !matches!(action, Action::Card(_))
                || !session
                    .play()
                    .is_some_and(|run| matches!(run.phase, Phase::Battle(_)))
            {
                dice.stop();
            }
        }
    }
}
