//! Generic visual feedback: character hit shaders, floating changes and outcome banners.
use bevy::{prelude::*, render::render_resource::AsBindGroup, shader::ShaderRef};
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Combatant {
    Player,
    Opponent,
}
impl Combatant {
    fn index(self) -> usize {
        match self {
            Self::Player => 0,
            Self::Opponent => 1,
        }
    }
}
#[derive(Asset, AsBindGroup, TypePath, Debug, Clone)]
pub struct HitFlashMaterial {
    #[uniform(0)]
    pub color: Vec4,
    /// Normalized atlas origin and extent, or (0,0,1,1) for a standalone sprite.
    #[uniform(0)]
    pub region: Vec4,
    #[texture(1)]
    #[sampler(2)]
    pub image: Handle<Image>,
}
impl UiMaterial for HitFlashMaterial {
    fn fragment_shader() -> ShaderRef {
        "embedded://ht_battle_view/hit_flash.wesl".into()
    }
}
#[derive(Message, Clone, Debug)]
pub struct BattleImpact {
    pub target: Combatant,
    pub amount: i32,
    pub label: String,
    pub harmful: bool,
}
#[derive(Message, Clone, Debug)]
pub struct BattleOutcome {
    pub duration: f32,
    pub title: String,
    pub detail: String,
    pub positive: bool,
}
#[derive(Resource, Default)]
pub struct ReducedMotion(pub bool);

fn toggle_motion(keys: Option<Res<ButtonInput<KeyCode>>>, mut reduced: ResMut<ReducedMotion>) {
    if keys.is_some_and(|k| k.just_pressed(KeyCode::F8)) {
        reduced.0 = !reduced.0;
    }
}
#[derive(Resource)]
pub struct FeedbackTheme {
    pub font: Handle<Font>,
    pub viewport: Vec2,
    /// Synchronizes hit flashes and floating numbers with the host animation clock.
    pub animation_speed: f32,
    pub top: f32,
}
impl Default for FeedbackTheme {
    fn default() -> Self {
        Self {
            font: default(),
            viewport: Vec2::new(1000., 800.),
            animation_speed: 1.,
            top: 30.,
        }
    }
}
#[derive(Resource, Default)]
pub(crate) struct ActorAnchors(pub [Vec2; 2]);
#[derive(Component)]
struct FloatingNumber {
    elapsed: f32,
    origin: Vec2,
}
#[derive(Component)]
struct OutcomeBanner {
    remaining: f32,
}
#[derive(Default)]
struct Flashes {
    remaining: [f32; 2],
    harmful: [bool; 2],
}
/// Kept separate so hosts can synchronize impacts with their dice/result presentation.
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BattleFeedbackSystems;
pub(crate) fn install(app: &mut App) {
    bevy::asset::embedded_asset!(app, "hit_flash.wesl");
    app.add_plugins(UiMaterialPlugin::<HitFlashMaterial>::default())
        .add_message::<BattleImpact>()
        .add_message::<BattleOutcome>()
        .init_resource::<FeedbackTheme>()
        .init_resource::<ReducedMotion>()
        .add_systems(Update, toggle_motion)
        .init_resource::<ActorAnchors>()
        .add_systems(
            Update,
            animate
                .in_set(BattleFeedbackSystems)
                .after(crate::BattleViewSystems),
        );
}
fn animate(
    mut commands: Commands,
    reduced: Option<Res<ReducedMotion>>,
    time: Res<Time>,
    theme: Res<FeedbackTheme>,
    anchors: Res<ActorAnchors>,
    mut impacts: MessageReader<BattleImpact>,
    mut outcomes: MessageReader<BattleOutcome>,
    mut materials: ResMut<Assets<HitFlashMaterial>>,
    mut actors: Query<(
        &Combatant,
        &MaterialNode<HitFlashMaterial>,
        &mut UiTransform,
    )>,
    mut flashes: Local<Flashes>,
    mut numbers: Query<(Entity, &mut FloatingNumber, &mut Node, &mut TextColor)>,
    mut banners: Query<(Entity, &mut OutcomeBanner, &mut TextColor), Without<FloatingNumber>>,
) {
    let still = reduced.is_some_and(|r| r.0);
    for (entity, mut number, mut node, mut color) in &mut numbers {
        number.elapsed += time.delta_secs() * theme.animation_speed;
        let t = (number.elapsed / 0.65).clamp(0., 1.);
        node.top = Val::Px(number.origin.y - if still { 0. } else { 65. * t });
        color.0 = color.0.with_alpha(((1. - t) * 2.).min(1.));
        if t >= 1. {
            commands.entity(entity).despawn();
        }
    }
    for (entity, mut banner, mut color) in &mut banners {
        banner.remaining -= time.delta_secs();
        color.0 = color.0.with_alpha((banner.remaining / 0.28).clamp(0., 1.));
        if banner.remaining <= 0. {
            commands.entity(entity).despawn();
        }
    }
    let mut lanes = [0_usize; 2];
    for (_, number, _, _) in &numbers {
        if number.elapsed < 0.24 {
            lanes[usize::from(number.origin.x > theme.viewport.x / 2.)] += 1;
        }
    }
    for impact in impacts.read() {
        if impact.amount == 0 && impact.label.is_empty() {
            continue;
        }
        let index = impact.target.index();
        flashes.remaining[index] = if still || (!impact.harmful && impact.amount <= 0) {
            0.
        } else {
            0.16
        };
        flashes.harmful[index] = impact.harmful;
        let color = if impact.harmful {
            Color::srgb(1., 0.8, 0.55)
        } else {
            Color::srgb(0.39, 0.91, 1.)
        };
        let anchor = if anchors.0[index] == Vec2::ZERO {
            Vec2::new(
                theme.viewport.x * if index == 0 { 0.15 } else { 0.85 },
                theme.viewport.y * 0.45,
            )
        } else {
            anchors.0[index]
        };
        let origin = anchor
            + Vec2::new(
                -28. + lanes[index] as f32 * 44.,
                -85. + lanes[index] as f32 * 22.,
            );
        lanes[index] += 1;
        commands.spawn((
            FloatingNumber {
                elapsed: 0.,
                origin,
            },
            GlobalZIndex(950),
            Pickable::IGNORE,
            Text::new(if impact.amount == 0 {
                impact.label.clone()
            } else {
                format!("{:+} {}", impact.amount, impact.label)
                    .trim_end()
                    .to_owned()
            }),
            TextFont::from_font_size(34.).with_font(theme.font.clone()),
            TextColor(color),
            TextShadow::default(),
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(origin.x),
                top: Val::Px(origin.y),
                ..default()
            },
        ));
    }
    if let Some(outcome) = outcomes.read().last() {
        for (entity, _, _) in &banners {
            commands.entity(entity).despawn();
        }
        let width = (theme.viewport.x * 0.45).min(510.);
        commands.spawn((
            OutcomeBanner {
                remaining: outcome.duration,
            },
            GlobalZIndex(960),
            Pickable::IGNORE,
            Text::new(format!("{}\n{}", outcome.title, outcome.detail)),
            TextFont::from_font_size(20.).with_font(theme.font.clone()),
            TextColor(if outcome.positive {
                Color::srgb(0.3, 1., 0.55)
            } else {
                Color::srgb(1., 0.3, 0.22)
            }),
            BackgroundColor(Color::srgba(0.035, 0.03, 0.11, 0.92)),
            TextLayout::justify(Justify::Center),
            TextShadow::default(),
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px((theme.viewport.x - width) / 2.),
                top: Val::Px(theme.top + (theme.viewport.y - theme.top) * 0.36),
                width: Val::Px(width),
                padding: UiRect::all(Val::Px(10.)),
                ..default()
            },
        ));
    }
    for value in &mut flashes.remaining {
        *value = (*value - time.delta_secs() * theme.animation_speed).max(0.);
    }
    for (actor, handle, mut pose) in &mut actors {
        let index = actor.index();
        let direction = if index == 0 { 1. } else { -1. };
        let t = (flashes.remaining[index] / 0.16).clamp(0., 1.);
        let recoil = if flashes.harmful[index] {
            (t * 1.5).min(1.)
        } else {
            0.
        };
        pose.translation = Val2::px(-direction * 14. * recoil, -3. * recoil);
        if let Some(mut material) = materials.get_mut(handle) {
            let tint = if flashes.harmful[index] {
                Color::srgb(1., 0.05, 0.03)
            } else {
                Color::srgb(0.1, 1., 0.35)
            };
            let strength = ((t - 0.25) * 1.6).clamp(0., 1.);
            if material.color.w != strength {
                material.color = tint.to_linear().to_vec4().with_w(strength);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn impacts_target_the_correct_actor_and_expire() {
        let mut app = App::new();
        app.init_resource::<Time>()
            .init_resource::<FeedbackTheme>()
            .init_resource::<ActorAnchors>()
            .init_resource::<Assets<HitFlashMaterial>>()
            .add_message::<BattleImpact>()
            .add_message::<BattleOutcome>()
            .add_systems(Update, animate);
        let player = app
            .world_mut()
            .resource_mut::<Assets<HitFlashMaterial>>()
            .add(HitFlashMaterial {
                color: Vec4::ZERO,
                region: Vec4::new(0., 0., 1., 1.),
                image: default(),
            });
        let opponent = app
            .world_mut()
            .resource_mut::<Assets<HitFlashMaterial>>()
            .add(HitFlashMaterial {
                color: Vec4::ZERO,
                region: Vec4::new(0., 0., 1., 1.),
                image: default(),
            });
        app.world_mut()
            .spawn((Combatant::Player, MaterialNode(player.clone())));
        app.world_mut()
            .spawn((Combatant::Opponent, MaterialNode(opponent.clone())));
        app.world_mut().write_message(BattleImpact {
            target: Combatant::Opponent,
            amount: -1,
            label: "Resolve".into(),
            harmful: true,
        });
        app.update();
        let origin = app
            .world_mut()
            .query::<(&FloatingNumber, &Text)>()
            .single(app.world())
            .unwrap();
        assert!(origin.0.origin.x > 500.);
        assert_eq!(origin.1.0, "-1 Resolve");
        let materials = app.world().resource::<Assets<HitFlashMaterial>>();
        assert_eq!(materials.get(&player).unwrap().color.w, 0.);
        assert!(materials.get(&opponent).unwrap().color.w > 0.);
        app.world_mut()
            .resource_mut::<Time>()
            .advance_by(std::time::Duration::from_secs(2));
        app.update();
        assert_eq!(
            app.world()
                .resource::<Assets<HitFlashMaterial>>()
                .get(&opponent)
                .unwrap()
                .color
                .w,
            0.
        );
        assert_eq!(
            app.world_mut()
                .query::<&FloatingNumber>()
                .iter(app.world())
                .count(),
            0
        );
    }

    #[test]
    fn hit_shader_parses_and_validates_its_texture_and_flash_bindings() {
        let shader = include_str!("hit_flash.wesl").replace(
            "import bevy_ui_render::ui_vertex_output::UiVertexOutput;",
            "struct UiVertexOutput { @builtin(position) position: vec4<f32>, @location(0) uv: vec2<f32> };");
        let module = naga::front::wgsl::parse_str(&shader).expect("valid flash shader");
        naga::valid::Validator::new(
            naga::valid::ValidationFlags::all(),
            naga::valid::Capabilities::all(),
        )
        .validate(&module)
        .unwrap();
    }
}
