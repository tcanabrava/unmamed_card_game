//! Developer helpers: `--screenshot` support.

use crate::prelude::*;

#[derive(Resource)]
pub(crate) struct DevScreenshot {
    pub(crate) path: String,
    pub(crate) frame: u32,
}

/// Waits for fonts and layout to settle, saves one screenshot, then quits.
pub(crate) fn dev_screenshot(
    mut commands: Commands,
    mut shot: ResMut<DevScreenshot>,
    mut exit: MessageWriter<AppExit>,
) {
    use bevy::render::view::screenshot::{Screenshot, save_to_disk};
    shot.frame += 1;
    if shot.frame == 90 {
        let _ = std::fs::remove_file(&shot.path);
        commands
            .spawn(Screenshot::primary_window())
            .observe(save_to_disk(shot.path.clone()));
    }
    if shot.frame > 120 && std::path::Path::new(&shot.path).exists() {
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
    }
}
