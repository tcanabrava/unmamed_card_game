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
mod cast_shadow;
mod feedback;
pub mod mock;
mod wipe;
pub use feedback::*;
pub use wipe::StageWipe;
mod dialog;
use bevy::prelude::*;
pub use dialog::*;

#[derive(Resource, Default, PartialEq, Clone)]
pub struct BattleView {
    pub stage: Option<Stage>,
}
/// How the fighters stand in a painted scene.
#[derive(PartialEq, Clone, Copy, Debug)]
pub struct Scenery {
    /// Height in the picture, from 0 at the top to 1, where the feet stand.
    /// Pick a line below any furniture painted behind the fighters.
    pub floor: f32,
    /// Enlarges the picture beyond the size that covers the stage.
    pub zoom: f32,
    /// Where the shadow of a fighter's head falls, relative to the feet and in
    /// fighter heights. Positive values point right and towards the viewer.
    pub shadow: Vec2,
    /// Colour of the light on the fighters. White leaves them as painted.
    pub light: Color,
}
impl Default for Scenery {
    fn default() -> Self {
        Self {
            floor: 0.705,
            zoom: 1.,
            shadow: Vec2::new(0.25, 0.18),
            light: Color::WHITE,
        }
    }
}
#[derive(PartialEq, Clone, Default)]
pub struct Stage {
    pub background: String,
    pub player: String,
    pub opponent: String,
    /// A second opponent, half a step behind the first.
    pub companion: Option<String>,
    pub background_ratio: f32,
    pub player_ratio: f32,
    pub opponent_ratio: f32,
    pub top: f32,
    pub size: Vec2,
    /// Space for the host's hand and controls below the fighters.
    pub bottom_clearance: f32,
    pub scenery: Scenery,
    /// Empty share of the player and opponent pictures below the shoes.
    pub footing: [f32; 2],
}
impl Stage {
    pub fn ground_offset(&self) -> f32 {
        let ground = (self.size.y * 0.30).max(225.).min(self.size.y * 0.37);
        ground.max(self.bottom_clearance.min(self.size.y * 0.42))
    }
    /// Align the painted floor with the fighters.
    /// Hosts use this same rectangle for effects attached to the scenery.
    pub fn backdrop_rect(&self) -> Rect {
        let area = self.size.max(Vec2::ONE);
        let width = area.x.max(area.y * self.background_ratio) * self.scenery.zoom;
        let size = Vec2::new(width, width / self.background_ratio);
        let mut origin = (area - size) * 0.5;
        origin.y = (area.y - self.ground_offset() - self.scenery.floor * size.y).min(0.);
        Rect::from_corners(origin, origin + size)
    }
    pub fn actor_height(&self, ratio: f32) -> f32 {
        (self.size.y * 0.42).min(self.size.x * 0.32 / ratio)
    }
    /// Where the companion's feet are, across the stage and above its bottom.
    pub fn companion_feet(&self) -> Vec2 {
        Vec2::new(
            self.size.x * 0.635,
            self.ground_offset() + self.actor_height(1.) * 0.07,
        )
    }
    /// The companion is a little further away.
    pub const COMPANION_SCALE: f32 = 0.88;
    /// Around the companion, in window pixels.
    pub fn companion_rect(&self) -> Rect {
        let feet = self.companion_feet();
        let height = self.actor_height(1.) * Self::COMPANION_SCALE;
        let ground = self.top + self.size.y - feet.y;
        Rect::new(
            feet.x - height * 0.27,
            ground - height,
            feet.x + height * 0.27,
            ground,
        )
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
        cast_shadow::install(app);
        wipe::install(app);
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
    mut shadows: ResMut<Assets<cast_shadow::ShadowMaterial>>,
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
    let backdrop = stage.backdrop_rect();
    let base = Color::srgb(0.035, 0.025, 0.085);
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
            BackgroundColor(base),
        ))
        .with_children(|root| {
            // Below the picture its floor continues as a mirror image, so the
            // hand never lies on a void.
            let copies = if backdrop.max.y < area.y { 2 } else { 1 };
            for copy in 0..copies {
                root.spawn((
                    Pickable::IGNORE,
                    BattleBackdrop,
                    ImageNode {
                        image: assets.load(background.clone()),
                        color: Color::srgb(0.86, 0.84, 0.92),
                        image_mode: NodeImageMode::Stretch,
                        flip_y: copy == 1,
                        ..default()
                    },
                    Node {
                        position_type: PositionType::Absolute,
                        left: Val::Px(backdrop.min.x),
                        top: Val::Px(backdrop.min.y + copy as f32 * (backdrop.height() - 1.)),
                        width: Val::Px(backdrop.width()),
                        height: Val::Px(backdrop.height()),
                        ..default()
                    },
                ));
            }
            if stage.bottom_clearance > 0. {
                // Darken the floor behind the fan, down to the edge of the stage.
                let fade = stage.ground_offset() * 0.72;
                root.spawn((
                    Pickable::IGNORE,
                    Node {
                        position_type: PositionType::Absolute,
                        top: Val::Px(area.y - fade),
                        width: Val::Percent(100.),
                        height: Val::Px(fade),
                        ..default()
                    },
                    BackgroundGradient::from(LinearGradient::to_bottom(vec![
                        ColorStop::auto(base.with_alpha(0.)),
                        ColorStop::percent(base.with_alpha(0.9), 85.),
                        ColorStop::auto(base),
                    ])),
                ));
            }
            let bottom = stage.ground_offset();
            let companion = stage
                .companion
                .as_deref()
                .map(|file| (Combatant::Companion, file, 1., 0.635));
            let fighters = [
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
            ];
            // The companion first, so the opponent stands in front.
            for (actor, file, ratio, fraction) in companion.into_iter().chain(fighters) {
                let behind = actor == Combatant::Companion;
                let height = stage.actor_height(ratio)
                    * if behind { Stage::COMPANION_SCALE } else { 1. };
                let bottom = if behind { stage.companion_feet().y } else { bottom };
                let x = area.x * fraction;
                let left = Val::Px(x - height * ratio / 2.);
                let index = actor.index();
                let filled = 1. - stage.footing.get(index).copied().unwrap_or(0.);
                anchors.0[index] = Vec2::new(x, stage.top + area.y - bottom - height * 0.7);
                root.spawn((
                    cast_shadow::CastShadow(actor),
                    Pickable::IGNORE,
                    MaterialNode(shadows.add(cast_shadow::ShadowMaterial::default())),
                    Node {
                        position_type: PositionType::Absolute,
                        ..default()
                    },
                ));
                root.spawn((
                    actor,
                    Pickable::IGNORE,
                    MaterialNode(materials.add(HitFlashMaterial {
                        image: assets.load(file.to_owned()),
                        color: Vec4::ZERO,
                        light: stage.scenery.light.to_linear().to_vec4()
                            * if behind { Vec4::new(0.62, 0.62, 0.7, 1.) } else { Vec4::ONE },
                        region: Vec4::new(0., 0., 1., filled),
                    })),
                    Node {
                        position_type: PositionType::Absolute,
                        left,
                        bottom: Val::Px(bottom),
                        width: Val::Px(height * ratio),
                        height: Val::Px(height * filled),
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
    fn painted_floor_meets_the_feet_at_every_window_size() {
        for size in [(1280., 720.), (1600., 960.), (1920., 1080.), (1024., 768.)] {
            for (floor, zoom) in [(0.775, 1.05), (0.86, 1.1)] {
                let stage = Stage {
                    background_ratio: 16. / 9.,
                    size: size.into(),
                    bottom_clearance: 320.,
                    scenery: Scenery {
                        floor,
                        zoom,
                        ..default()
                    },
                    ..default()
                };
                let picture = stage.backdrop_rect();
                let feet = stage.size.y - stage.ground_offset();
                assert!((picture.min.y + floor * picture.height() - feet).abs() < 0.5);
                assert!(picture.min.x <= 0. && picture.max.x >= stage.size.x);
                // One mirrored copy is enough to reach the bottom edge.
                assert!(picture.max.y + picture.height() > stage.size.y);
            }
        }
    }
}
