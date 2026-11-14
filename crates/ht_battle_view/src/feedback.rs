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
    pub title: String,
    pub detail: String,
    pub positive: bool,
}
#[derive(Resource)]
pub struct FeedbackTheme {
    pub font: Handle<Font>,
    pub viewport: Vec2,
    pub top: f32,
}
impl Default for FeedbackTheme {
    fn default() -> Self {
        Self {
            font: default(),
            viewport: Vec2::new(1000., 800.),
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
    elapsed: f32,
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
    time: Res<Time>,
    theme: Res<FeedbackTheme>,
    anchors: Res<ActorAnchors>,
    mut impacts: MessageReader<BattleImpact>,
    mut outcomes: MessageReader<BattleOutcome>,
    mut materials: ResMut<Assets<HitFlashMaterial>>,
    actors: Query<(&Combatant, &MaterialNode<HitFlashMaterial>)>,
    mut flashes: Local<Flashes>,
    mut numbers: Query<(Entity, &mut FloatingNumber, &mut Node, &mut TextColor)>,
    mut banners: Query<(Entity, &mut OutcomeBanner, &mut TextColor), Without<FloatingNumber>>,
) {
    for (entity, mut number, mut node, mut color) in &mut numbers {
        number.elapsed += time.delta_secs();
        let t = (number.elapsed / 1.6).clamp(0., 1.);
        node.top = Val::Px(number.origin.y - 75. * t);
        color.0 = color.0.with_alpha((1. - t).min(1.));
        if t >= 1. {
            commands.entity(entity).despawn();
        }
    }
    for (entity, mut banner, mut color) in &mut banners {
        banner.elapsed += time.delta_secs();
        if banner.elapsed > 2.5 {
            color.0 = color.0.with_alpha(((3.2 - banner.elapsed) / 0.7).max(0.));
        }
        if banner.elapsed >= 3.2 {
            commands.entity(entity).despawn();
        }
    }
    let mut lanes = [0_usize; 2];
    for impact in impacts.read() {
        if impact.amount == 0 {
            continue;
        }
        let index = impact.target.index();
        flashes.remaining[index] = 0.65;
        flashes.harmful[index] = impact.harmful;
        let color = if impact.harmful {
            Color::srgb(1., 0.22, 0.18)
        } else {
            Color::srgb(0.25, 1., 0.5)
        };
        let anchor = if anchors.0[index] == Vec2::ZERO {
            Vec2::new(
                theme.viewport.x * if index == 0 { 0.15 } else { 0.85 },
                theme.viewport.y * 0.45,
            )
        } else {
            anchors.0[index]
        };
        let origin = anchor + Vec2::new(-70., -25. - lanes[index] as f32 * 34.);
        lanes[index] += 1;
        commands.spawn((
            FloatingNumber {
                elapsed: 0.,
                origin,
            },
            GlobalZIndex(950),
            Pickable::IGNORE,
            Text::new(format!("{:+} {}", impact.amount, impact.label)),
            TextFont::from_font_size(28.).with_font(theme.font.clone()),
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
        commands.spawn((
            OutcomeBanner { elapsed: 0. },
            GlobalZIndex(960),
            Pickable::IGNORE,
            Text::new(format!("{}\n{}", outcome.title, outcome.detail)),
            TextFont::from_font_size(26.).with_font(theme.font.clone()),
            TextColor(if outcome.positive {
                Color::srgb(0.3, 1., 0.55)
            } else {
                Color::srgb(1., 0.3, 0.22)
            }),
            TextLayout::justify(Justify::Center),
            TextShadow::default(),
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px((theme.viewport.x - 540.).max(0.) / 2.),
                top: Val::Px(theme.top + 26.),
                width: Val::Px(540_f32.min(theme.viewport.x)),
                ..default()
            },
        ));
    }
    for value in &mut flashes.remaining {
        *value = (*value - time.delta_secs()).max(0.);
    }
    for (actor, handle) in &actors {
        let index = actor.index();
        if let Some(mut material) = materials.get_mut(handle) {
            let tint = if flashes.harmful[index] {
                Color::srgb(1., 0.05, 0.03)
            } else {
                Color::srgb(0.1, 1., 0.35)
            };
            let strength = (flashes.remaining[index] * 35.).sin().abs()
                * (flashes.remaining[index] / 0.65)
                * 0.9;
            material.color = tint.to_linear().to_vec4().with_w(strength);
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
                image: default(),
            });
        let opponent = app
            .world_mut()
            .resource_mut::<Assets<HitFlashMaterial>>()
            .add(HitFlashMaterial {
                color: Vec4::ZERO,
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
