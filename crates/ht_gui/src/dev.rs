//! Developer helpers: `--screenshot` support.

use crate::prelude::*;

#[derive(Resource)]
pub(crate) struct DevScreenshot {
    pub(crate) path: String,
    pub(crate) frame: u32,
}

/// Frames before `--screenshot`: shaders compile in the background first.
const SHOT_FRAME: u32 = 360;
/// `--travel-to` leaves early enough to be caught mid-walk by the screenshot.
const TRAVEL_FRAME: u32 = SHOT_FRAME - 40;

/// `--travel-to ID`: walk the pawn there once; the game itself stays put.
#[derive(Resource)]
pub(crate) struct DevTravel {
    pub(crate) to: String,
    pub(crate) frame: u32,
}

pub(crate) fn dev_travel(
    mut travel: ResMut<DevTravel>,
    state: Res<UiState>,
    terrain: Res<TerrainCache>,
    mut motion: ResMut<TravelMotion>,
    mut redraw: MessageWriter<bevy::window::RequestRedraw>,
) {
    if travel.frame > TRAVEL_FRAME {
        return;
    }
    redraw.write(bevy::window::RequestRedraw);
    travel.frame += 1;
    if travel.frame > TRAVEL_FRAME
        && let Some(path) = travel_path(&state.game, &terrain, &state.game.position, &travel.to)
    {
        motion.start(path);
    }
}

/// `--roll-movement`: roll once, early enough for the die to settle.
pub(crate) fn dev_roll(
    mut frame: Local<u32>,
    mut state: ResMut<UiState>,
    mut redraw: MessageWriter<bevy::window::RequestRedraw>,
) {
    if *frame > SHOT_FRAME {
        return;
    }
    redraw.write(bevy::window::RequestRedraw);
    *frame += 1;
    if *frame == SHOT_FRAME - 240 {
        state.dispatch(UiAction::RollBus);
    }
}

/// Waits for shaders, fonts and layout to settle, saves one screenshot, then quits.
pub(crate) fn dev_screenshot(
    mut commands: Commands,
    mut shot: ResMut<DevScreenshot>,
    mut exit: MessageWriter<AppExit>,
    mut redraw: MessageWriter<bevy::window::RequestRedraw>,
) {
    use bevy::render::view::screenshot::{Screenshot, save_to_disk};
    redraw.write(bevy::window::RequestRedraw);
    shot.frame += 1;
    if shot.frame == SHOT_FRAME {
        let _ = std::fs::remove_file(&shot.path);
        commands
            .spawn(Screenshot::primary_window())
            .observe(save_to_disk(shot.path.clone()));
    }
    if shot.frame > SHOT_FRAME + 30 && std::path::Path::new(&shot.path).exists() {
        exit.write(AppExit::Success);
    }
}

/// Let the camera settle before opening the dialog in automated previews.
pub(crate) fn dev_show_run_chooser(
    mut frame: Local<u32>,
    mut chooser: ResMut<RunChooser>,
    state: Res<UiState>,
) {
    *frame += 1;
    if *frame == 30 {
        chooser.show(&state);
        chooser.page = MenuPage::Student;
    }
}
