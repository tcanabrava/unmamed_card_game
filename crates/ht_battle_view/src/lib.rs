//! Bevy battle stages, dialogs, and controls. The host supplies translated
//! strings and resolves battle actions.
//!
//! # Connect a host
//!
//! 1. Add [`BattleViewPlugin`]. Populate [`BattleView::stage`] and
//!    [`BattleDialog`] from your host state. Stage asset paths are relative
//!    to Bevy's asset directory.
//! 2. Assign stable action IDs and pick a new dialog revision when the set
//!    of available actions changes. Read [`BattleAction`] messages after
//!    [`BattleInputSystems`]. Match both the dialog revision and action ID
//!    against current host state before dispatching.
//! 3. Update the view resources before [`BattleViewSystems`]. Send
//!    [`BattleImpact`] and [`BattleOutcome`] messages for feedback. Clear the
//!    stage and dialog when the battle closes.
//!
//! # Preview a battle
//!
//! The mock runner accepts a JSON [`mock::MockScenario`] with named states
//! and action transitions. Press R to reload the file or Backspace to reset
//! the scenario. Use `--assets DIR` for a separate asset directory.
//!
//! ```sh
//! cargo run --release -p ht_battle_view --example mock_battle
//! cargo run --release -p ht_battle_view --example mock_battle -- --check path/to/mock.json
//! ```
//!
//! The workspace fixture is at `crates/ht_battle_view/fixtures/negotiation.json`.
mod feedback;
pub mod mock;
pub use feedback::*;
mod dialog;
use bevy::prelude::*;
pub use dialog::*;

#[derive(Resource, Default, PartialEq, Clone)]
pub struct BattleView {
    pub stage: Option<Stage>,
}
#[derive(PartialEq, Clone)]
pub struct Stage {
    pub background: String,
    pub player: String,
    pub opponent: String,
    pub background_ratio: f32,
    pub player_ratio: f32,
    pub opponent_ratio: f32,
    pub top: f32,
    pub size: Vec2,
}
impl Stage {
    pub fn ground_offset(&self) -> f32 {
        // Leave the bottom row of controls clear even at the minimum hand height.
        (self.size.y * 0.30).max(225.).min(self.size.y * 0.37)
    }
    pub fn actor_height(&self, ratio: f32) -> f32 {
        (self.size.y * 0.42).min(self.size.x * 0.32 / ratio)
    }
    /// Attachment points for projectiles in stage-local pixels.
    pub fn casting_points(&self) -> [Vec2; 2] {
        let ground = self.size.y - self.ground_offset();
        let left = self.actor_height(self.player_ratio);
        let right = self.actor_height(self.opponent_ratio);
        [
            Vec2::new(self.size.x * 0.19 + left * 0.34, ground - left * 0.66),
            Vec2::new(self.size.x * 0.81 - right * 0.34, ground - right * 0.66),
        ]
    }
}
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BattleViewSystems;
pub struct BattleViewPlugin;
impl Plugin for BattleViewPlugin {
    fn build(&self, app: &mut App) {
        dialog::install(app);
        feedback::install(app);
        app.init_resource::<BattleView>()
            .add_systems(Update, render.in_set(BattleViewSystems));
    }
}
#[derive(Component)]
struct BattleStage;

#[derive(Component)]
pub struct BattleBackdrop;
fn render(
    mut commands: Commands,
    view: Res<BattleView>,
    assets: Res<AssetServer>,
    mut materials: ResMut<Assets<HitFlashMaterial>>,
    mut anchors: ResMut<feedback::ActorAnchors>,
    roots: Query<Entity, With<BattleStage>>,
    mut previous: Local<Option<BattleView>>,
) {
    if previous.as_ref() == Some(&*view) {
        return;
    }
    *previous = Some(view.clone());
    for entity in &roots {
        commands.entity(entity).despawn();
    }
    let Some(stage) = &view.stage else {
        return;
    };
    let background = &stage.background;
    let character = &stage.opponent;
    let area = Vec2::new((stage.size.x).max(1.), (stage.size.y).max(1.));
    let background_width = area.x.max(area.y * stage.background_ratio);
    let background_height = background_width / stage.background_ratio;
    commands
        .spawn((
            BattleStage,
            GlobalZIndex(6),
            Pickable::IGNORE,
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(0.),
                top: Val::Px(stage.top),
                width: Val::Px((stage.size.x).max(0.)),
                height: Val::Px((stage.size.y).max(0.)),
                overflow: Overflow::clip(),
                ..default()
            },
            BackgroundColor(Color::BLACK),
        ))
        .with_children(|root| {
            root.spawn((
                Pickable::IGNORE,
                BattleBackdrop,
                ImageNode {
                    image: assets.load(background.clone()),
                    color: Color::srgb(0.86, 0.84, 0.92),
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
            let bottom = stage.ground_offset();
            for (actor, file, ratio, fraction) in [
                (
                    Combatant::Player,
                    stage.player.as_str(),
                    stage.player_ratio,
                    0.19,
                ),
                (
                    Combatant::Opponent,
                    character.as_str(),
                    stage.opponent_ratio,
                    0.81,
                ),
            ] {
                let height = stage.actor_height(ratio);
                let x = area.x * fraction;
                let left = Val::Px(x - height * ratio / 2.);
                let index = if actor == Combatant::Player { 0 } else { 1 };
                anchors.0[index] = Vec2::new(x, stage.top + area.y - bottom - height * 0.7);
                root.spawn((
                    Pickable::IGNORE,
                    Node {
                        position_type: PositionType::Absolute,
                        left,
                        bottom: Val::Px(bottom + height * 0.011),
                        width: Val::Px(height * ratio),
                        height: Val::Px(height * 0.075),
                        border_radius: BorderRadius::MAX,
                        ..default()
                    },
                    BackgroundColor(Color::srgba(0.035, 0.02, 0.09, 0.65)),
                ));
                root.spawn((
                    actor,
                    Pickable::IGNORE,
                    MaterialNode(materials.add(HitFlashMaterial {
                        image: assets.load(file.to_owned()),
                        color: Vec4::ZERO,
                        region: Vec4::new(0., 0., 1., 1.),
                    })),
                    Node {
                        position_type: PositionType::Absolute,
                        left,
                        bottom: Val::Px(bottom),
                        width: Val::Px(height * ratio),
                        height: Val::Px(height),
                        ..default()
                    },
                ));
            }
        });
}
