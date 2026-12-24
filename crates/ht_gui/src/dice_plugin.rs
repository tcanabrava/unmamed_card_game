//! The dice dialog: the game's rolls shown with `ht_dice_view`.
use crate::prelude::*;
pub struct DicePlugin;
impl Plugin for DicePlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(ht_dice_view::DiceViewPlugin::default())
            .init_resource::<Presentation>()
            .add_systems(
                Update,
                sync_dice
                    .in_set(UiStage::Presentation)
                    .after(ht_dice_view::DiceViewSystems),
            )
            .configure_sets(
                Update,
                ht_dice_view::DiceViewSystems.in_set(UiStage::Presentation),
            )
            .add_systems(
                Update,
                (present_dice, dice_dock)
                    .chain()
                    .in_set(UiStage::Presentation)
                    .before(ht_dice_view::DiceViewSystems),
            );
    }
}
