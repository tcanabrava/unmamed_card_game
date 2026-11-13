//! Retained battle stage. Intent changes update controls without reloading the art.
use crate::prelude::*;

pub struct BattlePlugin;
impl Plugin for BattlePlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, battle_stage.in_set(UiStage::Panels));
    }
}
#[derive(Component)]
struct BattleStage;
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
    mut commands: Commands,
    state: Res<UiState>,
    motion: Res<TravelMotion>,
    assets: Res<AssetServer>,
    window: Single<&Window>,
    roots: Query<Entity, With<BattleStage>>,
    mut previous: Local<String>,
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
    let key = format!("{:?}:{:?}", enemy, (window.width(), window.height()));
    if *previous == key {
        return;
    }
    *previous = key;
    for entity in &roots {
        commands.entity(entity).despawn();
    }
    let Some(enemy) = enemy else {
        return;
    };
    let (background, character) = art(enemy);
    let area = Vec2::new(
        (window.width() - RIGHT).max(1.),
        (window.height() - TOP).max(1.),
    );
    let background_width = area.x.max(area.y * (1672. / 941.));
    let background_height = background_width * (941. / 1672.);
    commands
        .spawn((
            BattleStage,
            GlobalZIndex(6),
            Pickable::IGNORE,
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(0.),
                top: Val::Px(TOP),
                width: Val::Px((window.width() - RIGHT).max(0.)),
                height: Val::Px((window.height() - TOP).max(0.)),
                overflow: Overflow::clip(),
                ..default()
            },
            BackgroundColor(Color::BLACK),
        ))
        .with_children(|root| {
            root.spawn((
                Pickable::IGNORE,
                ImageNode {
                    image: assets.load(format!("battle/backgrounds/{background}.png")),
                    image_mode: NodeImageMode::Stretch,
                    ..default()
                },
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px((area.x - background_width) * 0.5),
                    top: Val::Px((area.y - background_height) * 0.5),
                    width: Val::Px(background_width),
                    height: Val::Px(background_height),
                    ..default()
                },
            ));
            for (file, left, right, width, bottom) in [
                ("student", Val::Px(25.), Val::Auto, 230., 75.),
                (character, Val::Auto, Val::Px(25.), 310., 155.),
            ] {
                let ratio: f32 = if file == "jury" {
                    1217. / 1293.
                } else {
                    2. / 3.
                };
                let height = (width / ratio).min(area.y * 0.58);
                root.spawn((
                    Pickable::IGNORE,
                    ImageNode::new(assets.load(format!("battle/characters/{file}.png"))),
                    Node {
                        position_type: PositionType::Absolute,
                        left,
                        right,
                        bottom: Val::Px(bottom),
                        width: Val::Px(height * ratio),
                        height: Val::Px(height),
                        ..default()
                    },
                ));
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
