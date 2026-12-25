//! How the map is shown, remembered between runs. The rules never use fog, so
//! switching it only changes what the player can see.
use crate::prelude::*;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Resource, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct MapOptions {
    /// Hide the city until the student has walked through it.
    pub fog: bool,
    #[serde(skip)]
    path: Option<PathBuf>,
}

impl MapOptions {
    /// `forced` (the `--fog` flag) applies to this session only.
    pub fn load(forced: bool) -> Self {
        let path = SaveSession::default_path().with_file_name("map-options.json");
        let stored = std::fs::read(&path)
            .ok()
            .and_then(|bytes| serde_json::from_slice::<Self>(&bytes).ok())
            .unwrap_or_default();
        Self { fog: forced || stored.fog, path: (!forced).then_some(path) }
    }

    fn save(&self) {
        let Some(path) = &self.path else { return };
        let written = path
            .parent()
            .map_or(Ok(()), std::fs::create_dir_all)
            .and_then(|()| std::fs::write(path, serde_json::to_vec_pretty(self)?));
        if let Err(error) = written {
            warn!("Cannot save map options: {error}");
        }
    }
}

/// The menu button that switches the fog.
#[derive(Component)]
pub(crate) struct FogToggle;

pub(crate) fn fog_chip(row: &mut ChildSpawnerCommands, fonts: &Fonts, on: bool) {
    let base = if on { TAB } else { PAPER_BUTTON };
    row.spawn((
        FogToggle,
        Node {
            padding: UiRect::axes(px(7.), px(4.)),
            border_radius: BorderRadius::all(px(5.)),
            ..default()
        },
        BackgroundColor(base),
        Hoverable { base, hover: if on { TAB } else { PAPER_HOVER } },
    ))
    .with_child(text(
        fonts,
        msg(if on { "menu-fog-on" } else { "menu-fog-off" }),
        12.,
        if on { Color::WHITE } else { INK },
    ));
}

pub(crate) fn toggle_fog(
    mut presses: MessageReader<PointerPress>,
    buttons: Query<(), With<FogToggle>>,
    mut options: ResMut<MapOptions>,
    mut exploration: ResMut<Exploration>,
    mut state: ResMut<UiState>,
) {
    if presses.read().any(|p| p.button == PointerButton::Primary && buttons.contains(p.entity)) {
        options.fog = !options.fog;
        options.save();
        // The open map charts everything; fog starts again from here.
        exploration.reset_run();
        state.dirty = true;
        state.map_dirty = true;
    }
}

/// Is what happens at `p` right now visible? With the fog off, everywhere is.
pub(crate) fn in_sight(exploration: &Exploration, terrain: &TerrainCache, p: Vec2) -> bool {
    terrain.open_map || exploration.visible(p)
}

pub(crate) fn hide_fog(
    options: Res<MapOptions>,
    mut terrain: ResMut<TerrainCache>,
    mut planes: Query<&mut Visibility, With<FogPlane>>,
) {
    if terrain.open_map == options.fog {
        terrain.open_map = !options.fog;
    }
    let wanted = if options.fog { Visibility::Inherited } else { Visibility::Hidden };
    for mut plane in &mut planes {
        plane.set_if_neq(wanted);
    }
}
