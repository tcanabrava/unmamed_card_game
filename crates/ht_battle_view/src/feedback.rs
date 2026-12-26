//! Generic visual feedback: character hit shaders, floating changes and outcome banners.
use bevy::{prelude::*, render::render_resource::AsBindGroup, shader::ShaderRef};
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Combatant {
    Player,
    Opponent,
    /// Waits behind the opponent.
    Companion,
}
impl Combatant {
    pub(crate) fn index(self) -> usize {
        match self {
            Self::Player => 0,
            Self::Opponent => 1,
            Self::Companion => 2,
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
    /// Linear colour of the light in the scene; white leaves the sprite as painted.
    #[uniform(0)]
    pub light: Vec4,
    #[texture(1)]
    #[sampler(2)]
    pub image: Handle<Image>,
}
impl Default for HitFlashMaterial {
    fn default() -> Self {
        Self {
            color: Vec4::ZERO,
            region: Vec4::new(0., 0., 1., 1.),
            light: Vec4::ONE,
            image: default(),
        }
    }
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
pub(crate) struct ActorAnchors(pub [Vec2; 3]);
#[derive(Component)]
struct FloatingNumber {
    elapsed: f32,
    target: Combatant,
    row: usize,
    text_size: f32,
}

// Keep contact results outside the faces, clear of the card at center.
// The vertical gap is larger than the drift so a reused row cannot collide
// with an older strike, even when two hits arrive in one frame.
fn place_number(
    node: &mut Node,
    number: &FloatingNumber,
    theme: &FeedbackTheme,
    anchors: &ActorAnchors,
    still: bool,
) -> f32 {
    let area = theme.viewport;
    let scale = (area.x / 1180.)
        .min((area.y - theme.top) / 720.)
        .clamp(0.78, 1.15);
    let anchor = anchors.0[number.target.index()];
    let y = if anchor == Vec2::ZERO {
        area.y * 0.42
    } else {
        anchor.y
    };
    let width = (area.x * 0.13).min(150. * scale);
    let edge = (area.x * 0.02).min(28.);
    let rise = if still {
        0.
    } else {
        6. * (number.elapsed / LIFETIME).min(1.)
    };
    let x = if number.target == Combatant::Player {
        edge
    } else {
        area.x - edge - width
    };
    node.left = px(x);
    node.top = px(y + (number.row as f32 * 46. + 24. - rise) * scale);
    node.width = px(width);
    let size = number.text_size * scale;
    node.padding = UiRect::vertical(px((34. * scale - size * 1.2) / 2.));
    size
}

const LIFETIME: f32 = 0.8;
const PLATE: Color = Color::srgb(0.045, 0.035, 0.11);

impl BattleImpact {
    fn color(&self) -> Color {
        match (self.harmful, self.amount) {
            (true, n) if n < 0 => Color::srgb(1., 0.56, 0.39),
            (true, _) => Color::srgb(1., 0.59, 0.91),
            (false, n) if n > 0 => Color::srgb(0.43, 1., 0.73),
            (false, _) => Color::srgb(0.44, 0.87, 1.),
        }
    }
}

#[derive(Component)]
struct OutcomeBanner {
    remaining: f32,
}
#[derive(Default)]
struct Flashes {
    remaining: [f32; 3],
    harmful: [bool; 3],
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
    mut numbers: Query<(
        Entity,
        &mut FloatingNumber,
        &mut Node,
        &mut TextFont,
        &mut TextColor,
        &mut BackgroundColor,
        &mut BorderColor,
    )>,
    mut banners: Query<(Entity, &mut OutcomeBanner, &mut TextColor), Without<FloatingNumber>>,
) {
    let still = reduced.is_some_and(|r| r.0);
    let dt = time.delta_secs() * theme.animation_speed;
    for value in &mut flashes.remaining {
        *value = if still { 0. } else { (*value - dt).max(0.) };
    }
    let mut occupied = [Vec::new(), Vec::new(), Vec::new()];
    for (entity, mut number, mut node, mut font, mut color, mut bg, mut border) in &mut numbers {
        number.elapsed += dt;
        if number.elapsed >= LIFETIME {
            commands.entity(entity).despawn();
            continue;
        }
        occupied[number.target.index()].push(number.row);
        let size = place_number(&mut node, &number, &theme, &anchors, still);
        if font.font_size != size.into() {
            font.font_size = size.into();
        }
        let alpha = ((LIFETIME - number.elapsed) / 0.23).min(1.);
        color.0 = color.0.with_alpha(alpha);
        bg.0 = PLATE.with_alpha(alpha * 0.94);
        *border = BorderColor::all(color.0);
    }
    for (entity, mut banner, mut color) in &mut banners {
        banner.remaining -= time.delta_secs();
        color.0 = color.0.with_alpha((banner.remaining / 0.28).clamp(0., 1.));
        if banner.remaining <= 0. {
            commands.entity(entity).despawn();
        }
    }
    for impact in impacts.read() {
        if impact.amount == 0 && impact.label.is_empty() {
            continue;
        }
        let index = impact.target.index();
        // A status or block must never cancel recoil from a simultaneous hit.
        let damage = impact.harmful && impact.amount < 0;
        if !still
            && (damage || (!impact.harmful && impact.amount > 0 && flashes.remaining[index] == 0.))
        {
            flashes.remaining[index] = 0.16;
            flashes.harmful[index] = damage;
        }
        let rows = &mut occupied[index];
        let mut row = 0;
        while rows.contains(&row) {
            row += 1;
        }
        rows.push(row);
        let label = if impact.amount == 0 {
            impact.label.clone()
        } else {
            format!("{:+} {}", impact.amount, impact.label)
                .trim_end()
                .to_owned()
        };
        let size: f32 = if damage { 23. } else { 18. };
        let number = FloatingNumber {
            elapsed: 0.,
            target: impact.target,
            row,
            text_size: size.min(178. / label.chars().count() as f32),
        };
        let mut node = Node {
            position_type: PositionType::Absolute,
            border: if index == 0 {
                UiRect::left(px(4))
            } else {
                UiRect::right(px(4))
            },
            border_radius: BorderRadius::all(px(4)),
            ..default()
        };
        let size = place_number(&mut node, &number, &theme, &anchors, still);
        let color = impact.color();
        commands.spawn((
            number,
            GlobalZIndex(62),
            Pickable::IGNORE,
            Text::new(label),
            TextFont::from_font_size(size).with_font(theme.font.clone()),
            TextLayout::justify(Justify::Center),
            TextColor(color),
            BorderColor::all(color),
            BackgroundColor(PLATE.with_alpha(0.94)),
            node,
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
            let color = tint.to_linear().to_vec4().with_w(strength);
            if material.color != color {
                material.color = color;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn feedback_app() -> App {
        let mut app = App::new();
        app.init_resource::<Time>()
            .init_resource::<FeedbackTheme>()
            .init_resource::<ActorAnchors>()
            .init_resource::<Assets<HitFlashMaterial>>()
            .add_message::<BattleImpact>()
            .add_message::<BattleOutcome>()
            .add_systems(Update, animate);
        app
    }

    #[test]
    fn strikes_stack_per_fighter_and_pause_with_playback() {
        use Combatant::{Opponent, Player};
        let mut app = feedback_app();
        app.insert_resource(ReducedMotion(true));
        app.world_mut().resource_mut::<FeedbackTheme>().viewport = Vec2::new(960., 700.);
        let hit = BattleImpact {
            target: Player,
            amount: -1,
            label: "HP".into(),
            harmful: true,
        };
        app.world_mut().write_message(BattleImpact {
            target: Player,
            amount: 0,
            label: "3 blocked".into(),
            harmful: false,
        });
        app.world_mut().write_message(hit.clone());
        app.update();
        app.world_mut()
            .resource_mut::<Time>()
            .advance_by(std::time::Duration::from_millis(150));
        app.world_mut().write_message(BattleImpact {
            target: Opponent,
            ..hit.clone()
        });
        app.world_mut().write_message(hit);
        app.update();

        app.world_mut()
            .resource_mut::<FeedbackTheme>()
            .animation_speed = 0.;
        app.world_mut()
            .resource_mut::<Time>()
            .advance_by(std::time::Duration::from_secs(2));
        app.update();
        let mut rows = app
            .world_mut()
            .query::<(&FloatingNumber, &Node)>()
            .iter(app.world())
            .map(|(n, node)| (n.target.index(), n.row, node.top, node.left))
            .collect::<Vec<_>>();
        rows.sort_by_key(|r| (r.0, r.1));
        assert_eq!(rows.len(), 4);
        for i in 0..3 {
            assert_eq!((rows[i].0, rows[i].1), (0, i));
        }
        assert_eq!((rows[3].0, rows[3].1), (1, 0));
        assert_eq!(rows[0].2, rows[3].2);
        assert_ne!(rows[0].3, rows[3].3);
        for pair in rows[..3].windows(2) {
            let (Val::Px(a), Val::Px(b)) = (pair[0].2, pair[1].2) else {
                panic!()
            };
            assert!(b - a > 32.);
        }
    }

    #[test]
    fn impacts_target_the_correct_actor_and_expire() {
        let mut app = feedback_app();
        let player = app
            .world_mut()
            .resource_mut::<Assets<HitFlashMaterial>>()
            .add(HitFlashMaterial::default());
        let opponent = app
            .world_mut()
            .resource_mut::<Assets<HitFlashMaterial>>()
            .add(HitFlashMaterial::default());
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
        assert_eq!(origin.0.target, Combatant::Opponent);
        assert_eq!(origin.1.0, "-1 Resolve");
        let materials = app.world().resource::<Assets<HitFlashMaterial>>();
        assert_eq!(materials.get(&player).unwrap().color.w, 0.);
        assert!(materials.get(&opponent).unwrap().color.w > 0.);
        app.world_mut().write_message(BattleImpact {
            target: Combatant::Opponent,
            amount: 3,
            label: "Shield".into(),
            harmful: false,
        });
        app.update();
        let materials = app.world().resource::<Assets<HitFlashMaterial>>();
        let tint = materials.get(&opponent).unwrap().color;
        assert!(tint.x > tint.y, "shield gain must preserve the hit flash");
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
