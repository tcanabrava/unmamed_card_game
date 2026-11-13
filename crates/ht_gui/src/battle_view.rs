//! Game-specific opponent artwork and battle visibility.
use crate::prelude::*;
use ht_battle_view::{BattleView, BattleViewPlugin, BattleViewSystems, Stage};
pub struct BattlePlugin;
impl Plugin for BattlePlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(BattleViewPlugin).add_systems(
            Update,
            battle_stage
                .in_set(UiStage::Panels)
                .before(BattleViewSystems),
        );
    }
}
fn art(enemy: &str) -> (&'static str, &str) {
    let background = match enemy {
        "landlord" => "housing",
        "housing_office" => "office",
        "police" => "street",
        "aggressive_drunk" | "expensive_waiter" => "cafe",
        "christmas_vendor" => "market",
        _ => "campus",
    };
    (background, enemy)
}
fn battle_stage(
    state: Res<UiState>,
    motion: Res<TravelMotion>,
    window: Single<&Window>,
    mut view: ResMut<BattleView>,
) {
    let enemy = if motion.busy() {
        None
    } else {
        match &state.game.phase {
            Phase::Encounter(enc) => Some(enc.enemy.as_str()),
            Phase::FinalExam(_) => Some("jury"),
            _ => None,
        }
    };
    view.stage = enemy.map(|enemy| {
        let (background, character) = art(enemy);
        Stage {
            background: format!("battle/backgrounds/{background}.png"),
            player: "battle/characters/student.png".into(),
            opponent: format!("battle/characters/{character}.png"),
            background_ratio: 1672. / 941.,
            player_ratio: 2. / 3.,
            opponent_ratio: if enemy == "jury" {
                1217. / 1293.
            } else {
                2. / 3.
            },
            top: TOP,
            size: Vec2::new(
                (window.width() - RIGHT).max(0.),
                (window.height() - TOP).max(0.),
            ),
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_opponent_has_art() {
        let data =
            ht_core::GameData::load(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/data"))
                .unwrap();
        for id in data.enemies.keys().map(String::as_str).chain(["jury"]) {
            let (background, character) = art(id);
            for path in [
                format!("backgrounds/{background}"),
                format!("characters/{character}"),
            ] {
                assert!(
                    std::path::Path::new(concat!(
                        env!("CARGO_MANIFEST_DIR"),
                        "/../../assets/battle"
                    ))
                    .join(format!("{path}.png"))
                    .exists(),
                    "missing {path}"
                );
            }
        }
    }
}
