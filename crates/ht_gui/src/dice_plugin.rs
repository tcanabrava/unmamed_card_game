//! Isolated dice scene and roll presentation.
use crate::prelude::*;
pub struct DicePlugin;
impl Plugin for DicePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Presentation>()
            .add_systems(Startup, setup_dice_scene)
            .add_systems(Update, animate_dice.in_set(UiStage::Presentation));
    }
}
