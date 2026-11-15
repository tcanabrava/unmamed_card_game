//! 3D dice for Bevy.
//!
//! Knows nothing about any particular game: a host asks for a die with a
//! number of sides and shows the result it already rolled (for example with
//! `ht_dice::Rng`). Presentation never consumes gameplay randomness.
//!
//! - [`mesh`]: bevelled d4 / d6 / d8 / d12 / d20 meshes with numbered faces.
//! - [`labels`]: the numeral atlas those faces are textured with.
//! - [`scene`]: an off-screen lit scene rendered into an image, and the
//!   clock of one roll.
//!
//! ```ignore
//! app.add_plugins(DiceViewPlugin::default());
//! // when the rules produce a roll:
//! roller.start(20, 17);                       // ResMut<DiceRoller>
//! commands.spawn(ImageNode::new(scene.image.clone()));   // Res<DiceScene>
//! // roller.skip() on a click, roller.revealed() / roller.busy() to follow it
//! ```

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
