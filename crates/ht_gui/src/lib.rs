//! The Bevy front-end for Hostile Takeover. It adapts the game state to the map,
//! battle, card, and dice view crates.
//!
//! Load campaign data using [`ht_core::GameData`] and pass it with a seed to
//! [`run`]. Set [`GuiOptions::assets`] to the game's asset directory.
//! For a custom campaign, set `HT_CITY_DATA` at build time to bake the same
//! data directory that the host supplies at runtime as [`GuiOptions::data_dir`]
//! or with the binary's `--data` option.

mod battle_view;
mod battle_pair;
mod battle_transition;
mod battle_actions;
mod battle_feedback;
mod battle_ending;
mod battle_health;
mod battle_combo;
mod battle_rehearsal;
mod battle_fx;
mod battle_poses;
mod battle_options;
mod battle_sound;
mod battle_art;
mod enemy_card;
mod camera;
mod card_animation;
mod map_card_fx;
mod cards_plugin;
mod card_gallery;
mod reward;
mod store_view;
mod dice_plugin;
mod ending_view;
mod exam_view;
mod dice_presentation;
mod frame_pacing;
mod map_plugin;
mod piles;
pub use cards_plugin::CardsPlugin;
pub use dice_plugin::DicePlugin;
pub use map_plugin::CityMapPlugin;
mod campaign_progress;
mod card_guidance;
mod cards;
mod dev;
mod exploration;
mod guidance;
mod input;
mod map_view;
mod markers;
mod navigation;
mod overlay;
mod edge_markers;
mod map_options;
mod palette;
mod pawns;
mod place_tooltip;
mod panels;
mod radial_menu;
mod route_arcs;
mod route_ribbon;
mod mipmaps;
mod next_steps;
mod opening;
mod persistence;
mod playtest;
mod practice;
pub use practice::run_practice;
mod story;
mod student_look;
mod student_page;
mod routes;
pub use routes::run as run_routes;
pub use playtest::prepare_playtests;
mod localization;
#[cfg(test)]
mod localization_tests;
mod menu_screen;
mod places;
mod run_chooser;
mod setup;
mod state;
mod terrain_view;
mod travel_animation;
mod weather;
mod widgets;

/// Everything the modules share: Bevy, the rules crate, and each other.
mod prelude {
    pub(crate) use crate::camera::*;
    pub(crate) use crate::campaign_progress::*;
    pub(crate) use crate::card_animation::*;
    pub(crate) use crate::card_guidance::*;
    pub(crate) use crate::cards::*;
    pub(crate) use crate::dev::*;
    pub(crate) use ht_dice_view::{DiceRoller, DiceScene};
    pub(crate) use crate::dice_presentation::*;
    pub(crate) use crate::exploration::*;
    pub(crate) use crate::guidance::*;
    pub(crate) use crate::input::*;
    pub(crate) use crate::localization::*;
    pub(crate) use ht_map_view::*;
    pub(crate) use crate::map_view::*;
    pub(crate) use crate::markers::*;
    pub(crate) use crate::menu_screen::*;
    pub(crate) use crate::edge_markers::*;
    pub(crate) use crate::map_options::*;
    pub(crate) use crate::navigation::*;
    pub(crate) use crate::opening::*;
    pub(crate) use crate::overlay::*;
    pub(crate) use crate::palette::*;
    pub(crate) use crate::panels::*;
    pub(crate) use crate::persistence::*;
    pub(crate) use crate::piles::*;
    pub(crate) use crate::place_tooltip::*;
    pub(crate) use crate::places::*;
    pub(crate) use crate::run_chooser::*;
    pub(crate) use crate::setup::*;
    pub(crate) use crate::state::*;
    pub(crate) use crate::story::*;
    pub(crate) use crate::student_look::*;
    pub(crate) use crate::student_page::*;
    pub(crate) use crate::terrain_view::*;
    pub(crate) use crate::travel_animation::*;
    pub(crate) use crate::weather::*;
    pub(crate) use crate::widgets::*;
    pub(crate) use crate::*;
    pub(crate) use bevy::input::mouse::{MouseScrollUnit, MouseWheel};
    pub(crate) use bevy::picking::hover::HoverMap;
    pub(crate) use bevy::picking::pointer::PointerId;
    pub(crate) use bevy::picking::prelude::{PointerButton, PointerOut, PointerOver, PointerPress};
    pub(crate) use bevy::prelude::*;
    pub(crate) use ht_core::data::{CardKind, Effect, GameData};
    pub(crate) use ht_core::game::{DeckStyle, Game, Phase};
    pub(crate) use std::collections::{BTreeSet, VecDeque};
    pub(crate) use std::sync::Arc;
}

use prelude::*;
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum UiStage {
    Input,
    Map,
    Panels,
    Presentation,
    Dialogs,
    MapOverlays,
}

pub(crate) const TOP: f32 = 56.0;

pub(crate) const RIGHT: f32 = 0.0;

pub(crate) const LOG_KEEP: usize = 300;

/// Poker-size playing card (63 x 88 mm) at ~96 dpi.
pub(crate) const CARD_W: f32 = 240.0;

/// How much of an idle card sticks up from the bottom of the window.
pub(crate) const CARD_PEEK: f32 = 150.0;






/// Developer options, mainly for automated screenshots.
#[derive(Default)]
pub struct GuiOptions {
    pub deck_style: DeckStyle,
    /// Save a screenshot of the window to this file, then quit.
    pub screenshot: Option<String>,
    /// Let the bot make this many moves before showing the game.
    pub bot_steps: usize,
    /// Start with this hand card selected (lifted out of the fan).
    pub pick_card: Option<usize>,
    /// Initially inspect this stop, useful for reproducible UI screenshots.
    pub inspect_stop: Option<String>,
    /// Play the walk to this stop once, without moving the game.
    pub travel_to: Option<String>,
    /// Show this stop's tooltip as if the pointer were on it.
    pub hover_stop: Option<String>,
    /// Roll the movement die once after start-up.
    pub roll_movement: bool,
    /// Start with fog of war, without changing the stored preference.
    pub fog: bool,
    /// Start with the menu panel open.
    pub show_menu: bool,
    /// Initial camera zoom (1 = one map pixel per screen pixel; bigger = further away).
    pub zoom: Option<f32>,
    /// Disable screen-space ambient occlusion on the city camera.
    pub no_map_occlusion: bool,
    /// The `assets/` folder (fonts, data).
    pub assets: std::path::PathBuf,
    /// Actual game-data folder, including a custom --data override.
    pub data_dir: Option<std::path::PathBuf>,
    /// Open the run chooser initially, for reproducible UI previews.
    pub show_run_chooser: bool,
    pub show_pile: Option<String>,
    pub allow_transit: bool,
    pub save_file: Option<std::path::PathBuf>,
    pub resume: bool,
}

pub fn run(data: Arc<GameData>, seed: u64, options: GuiOptions) {
    let mut game = Game::new_with_deck(
        data.clone(), seed, Some(ht_core::game::Nationality::Avelune), options.deck_style,
    )
        .unwrap_or_else(|_| Game::new(data.clone(), seed));
    if options.bot_steps > 0 || options.screenshot.is_some() {
        game.story_page = 3;
    }
    if options.screenshot.is_none() {
        game.look = stored_look();
    }
    let transit_error = if options.allow_transit {
        game.set_travel_mode(ht_core::data::TravelMode::Transit)
            .err()
    } else {
        None
    };
    let mut bot_rng = ht_core::rng::Rng::new(seed ^ 0xB07);
    for _ in 0..options.bot_steps {
        if !ht_core::bot::smart_step(&mut game, &mut bot_rng) {
            break;
        }
    }
    let inspect_stop = options
        .inspect_stop
        .clone()
        .filter(|id| game.map().node(id).is_some());
    let mut state = UiState {
        game,
        data,
        dirty: true,
        map_dirty: true,
        log: VecDeque::new(),
        selected: Vec::new(),
        picked: options.pick_card,
        last_size: Vec2::ZERO,
        recenter: true,
        turn_marker: (0, 0),
        skip_opening: options.bot_steps > 0 || options.screenshot.is_some(),
        inspected: inspect_stop.clone(),
        finder: PlaceFinder {
            focus: inspect_stop,
            ..default()
        },
    };
    state.pull_log();
    if let Some(error) = transit_error {
        state.log.push_back(error);
    }

    let data_dir = options
        .data_dir
        .clone()
        .unwrap_or_else(|| options.assets.join("data"));
    let session = SaveSession::new(
        options.save_file.unwrap_or_else(SaveSession::default_path),
        data_dir.clone(),
    );
    let mut initial_exploration = Exploration::default();
    let mut initial_camera = CameraControl {
        zoom: options.zoom.unwrap_or(1.),
        ..default()
    };
    let mut resume_error = None;
    if options.resume
        && let Err(error) =
            session.resume(&mut state, &mut initial_exploration, &mut initial_camera)
        {
            resume_error = Some(error);
        }
    let travel_to = options.travel_to.clone();
    if let Some(id) = options.inspect_stop.or(options.travel_to)
        && state.game.map().node(&id).is_some()
    {
        state.inspected = Some(id.clone());
        state.finder.focus = Some(id);
    }
    if let Some(zoom) = options.zoom {
        initial_camera.zoom = zoom;
    }
    let mut chooser = RunChooser::new(&state, data_dir);
    chooser.progress = CampaignProgress::load(session.path.with_extension("progress.json"));
    if !options.resume && options.bot_steps == 0 && options.screenshot.is_none() {
        chooser.show_home(&state);
    }
    let resumed = options.resume && resume_error.is_none();
    if let Some(error) = resume_error {
        chooser.show_error(error);
    }
    chooser.has_run = resumed || options.bot_steps > 0;
    let presentation = Presentation::for_game(&state.game);
    let fight_actions = battle_actions::FightActions::load(options.assets.join("battle/actions.json"))
        .unwrap_or_else(|error| panic!("Invalid battle actions: {error}"));
    let mut app = App::new();
    app.add_plugins(
        DefaultPlugins
            .set(AssetPlugin {
                file_path: options.assets.to_string_lossy().into_owned(),
                ..default()
            })
            .set(TaskPoolPlugin {
                task_pool_options: frame_pacing::task_pools(),
            })
            .set(WindowPlugin {
                primary_window: Some(Window {
                    title: "Hostile Takeover".into(),
                    resolution: (1600u32, 960u32).into(),
                    ..default()
                }),
                ..default()
            }),
    )
    .insert_resource(frame_pacing::settings())
    .insert_resource(fight_actions)
    .insert_resource(state)
    .insert_resource(presentation)
    .insert_resource(chooser)
    .init_resource::<reward::Focus>()
    .init_resource::<store_view::Focus>()
    .insert_resource(initial_exploration)
    .insert_resource(session)
    .insert_resource(PileBrowser::preview(options.show_pile.as_deref()))
    .insert_resource(initial_camera)
    .insert_resource(ht_map_view::MapLighting {
        ambient_occlusion: !options.no_map_occlusion,
        ..default()
    })
    .configure_sets(
        Update,
        (
            UiStage::Input,
            UiStage::Map,
            UiStage::Panels,
            UiStage::Presentation,
            UiStage::Dialogs,
            UiStage::MapOverlays,
        )
            .chain(),
    )
    .add_plugins((
        GameLocalizationPlugin,
        CityMapPlugin,
        OpeningPlugin,
        radial_menu::PlaceMenuPlugin,
        battle_view::BattlePlugin,
        DicePlugin,
        CardsPlugin,
        StudentPlugin(options.assets.clone()),
    ))
    .add_systems(Startup, setup)
    .add_systems(
        Update,
        (reward::input, store_view::input)
            .chain()
            .in_set(UiStage::Input)
            .before(handle_clicks),
    )
    .add_systems(
        Update,
        (handle_clicks, handle_keys, scroll_panels, handle_hover)
            .chain()
            .in_set(UiStage::Input),
    )
    .add_systems(
        Update,
        (rebuild_ui, rebuild_encounter_overlay)
            .chain()
            .after(battle_view::battle_stage)
            .run_if(battle_view::can_refresh_panels)
            .in_set(UiStage::Panels),
    )
    .add_systems(
        Update,
        (update_campaign_progress, render_story.run_if(battle_ending::map_visible), render_run_chooser)
            .chain()
            .in_set(UiStage::Dialogs),
    );
    app.insert_resource(HistoryView { menu_open: options.show_menu, ..default() });
    app.insert_resource(MapOptions::load(options.fog))
        .add_systems(Update, toggle_fog.in_set(UiStage::Input));
    app.add_systems(Update, exit_from_menu);
    app.add_systems(Last, frame_pacing::keep_awake);
    if options.show_run_chooser {
        app.add_systems(
            Update,
            dev_show_run_chooser
                .after(camera_control)
                .before(render_run_chooser),
        );
    }
    if options.roll_movement {
        app.add_systems(Update, dev_roll.before(UiStage::Input));
    }
    if let Some(id) = options.hover_stop {
        app.insert_resource(place_tooltip::DevHover(id));
    }
    if let Some(id) = travel_to {
        app.insert_resource(DevTravel { to: id, frame: 0 })
            .add_systems(Update, dev_travel.after(update_street_preview).before(route_arcs::describe_route_overlay));
    }
    if let Some(path) = options.screenshot {
        app.insert_resource(DevScreenshot { path, frame: 0 })
            .add_systems(Update, dev_screenshot);
    }
    app.run();
}
