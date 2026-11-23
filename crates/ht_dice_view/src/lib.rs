//! 3D dice and a roll animation for Bevy. The host supplies the rolled face
//! and decides when to apply the result.
//!
//! Add [`DiceViewPlugin`] alongside Bevy's default plugins. Display
//! [`DiceScene::image`] in an [`ImageNode`].
//! Reserve a free render layer for the off-screen dice camera.
//! In a system that runs before [`DiceViewSystems`], call
//! [`DiceRoller::start`] with the number of sides and the rolled face.
//! Supported dice are d4, d6, d8, d12, and d20.
//!
//! Use [`DiceRoller::revealed`] to detect when the face is shown and
//! [`DiceRoller::busy`] to track animation completion. Call
//! [`DiceRoller::skip`] to reveal the face early.
//!
//! ```no_run
//! use bevy::prelude::*;
//! use ht_dice_view::{DiceRoller, DiceScene, DiceViewPlugin, DiceViewSystems};
//!
//! fn setup_ui_camera(mut commands: Commands) {
//!     commands.spawn(Camera2d);
//! }
//!
//! fn show_roll(mut commands: Commands, scene: Res<DiceScene>, mut roll: ResMut<DiceRoller>) {
//!     roll.start(20, 17); // The host already rolled a 17.
//!     commands.spawn(ImageNode::new(scene.image.clone()));
//! }
//!
//! App::new()
//!     .add_plugins((DefaultPlugins, DiceViewPlugin::default()))
//!     .add_systems(Startup, setup_ui_camera)
//!     .add_systems(Update, show_roll.run_if(run_once).before(DiceViewSystems))
//!     .run();
//! ```
//!
//! See [`mesh`] for the die geometry and [`labels`] for the numbered face atlas.

pub mod labels;
pub mod mesh;
pub mod scene;

use bevy::prelude::*;
pub use scene::{DONE, DiceRoller, DiceScene, DiceViewConfig, REVEAL};

/// The system that advances the roll. Start or skip a roll before it.
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct DiceViewSystems;

/// Adds the dice scene and its roll animation.
pub struct DiceViewPlugin {
    /// Render layer reserved for the dice scene (default 1).
    pub render_layer: usize,
}
impl Default for DiceViewPlugin {
    fn default() -> Self {
        Self { render_layer: 1 }
    }
}
impl Plugin for DiceViewPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(DiceViewConfig {
            render_layer: self.render_layer,
        })
        .init_resource::<DiceRoller>()
        .add_systems(Startup, scene::setup_dice_scene)
        .add_systems(Update, scene::animate_dice_scene.in_set(DiceViewSystems));
    }
}
