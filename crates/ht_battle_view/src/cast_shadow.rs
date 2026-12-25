//! Shadows made from the fighters' own silhouettes, so they stand on the
//! painted floor in every pose.
use super::{BattleView, Combatant, HitFlashMaterial};
use bevy::{prelude::*, render::render_resource::AsBindGroup, shader::ShaderRef, ui::UiSystems};

#[derive(Component)]
pub(crate) struct CastShadow(pub Combatant);

#[derive(Asset, AsBindGroup, TypePath, Debug, Clone, Default)]
pub(crate) struct ShadowMaterial {
    #[uniform(0)]
    color: Vec4,
    #[uniform(0)]
    region: Vec4,
    #[uniform(0)]
    size: Vec4,
    #[uniform(0)]
    cast: Vec4,
    #[texture(1)]
    #[sampler(2)]
    image: Handle<Image>,
}
impl UiMaterial for ShadowMaterial {
    fn fragment_shader() -> ShaderRef {
        "embedded://ht_battle_view/cast_shadow.wesl".into()
    }
}

pub(super) fn install(app: &mut App) {
    bevy::asset::embedded_asset!(app, "cast_shadow.wesl");
    app.add_plugins(UiMaterialPlugin::<ShadowMaterial>::default())
        .add_systems(PostUpdate, follow.before(UiSystems::Layout));
}

/// Hosts change a fighter's frame and size, and feedback moves it. Copy the
/// result after all of them have run.
fn follow(
    view: Res<BattleView>,
    fighters: Res<Assets<HitFlashMaterial>>,
    mut materials: ResMut<Assets<ShadowMaterial>>,
    actors: Query<
        (
            &Combatant,
            &MaterialNode<HitFlashMaterial>,
            &Node,
            &UiTransform,
        ),
        Without<CastShadow>,
    >,
    mut shadows: Query<(
        &CastShadow,
        &MaterialNode<ShadowMaterial>,
        &mut Node,
        &mut UiTransform,
    )>,
) {
    let Some(stage) = &view.stage else {
        return;
    };
    for (shadow, handle, mut node, mut transform) in &mut shadows {
        let Some((_, body, frame, motion)) = actors.iter().find(|(who, ..)| **who == shadow.0)
        else {
            continue;
        };
        let (Some(body), Val::Px(left), Val::Px(bottom), Val::Px(width), Val::Px(height)) = (
            fighters.get(body),
            frame.left,
            frame.bottom,
            frame.width,
            frame.height,
        ) else {
            continue;
        };
        // Lengths follow the standing height: a crouch must not move the light.
        let reach = stage.scenery.shadow * Vec2::new(height, stage.actor_height(1.));
        let blur = 0.1 * stage.actor_height(1.);
        let origin = Vec2::new((-reach.x).max(0.) + blur, blur);
        let size = Vec2::new(width + reach.x.abs(), reach.y) + 2. * blur;
        let next = Node {
            left: px(left - origin.x),
            bottom: px(bottom + origin.y - size.y),
            width: px(size.x),
            height: px(size.y),
            ..node.clone()
        };
        node.set_if_neq(next);
        // A recoiling fighter hops; the shadow stays on the floor.
        transform.set_if_neq(UiTransform::from_translation(Val2::new(
            motion.translation.x,
            px(0),
        )));
        let current = ShadowMaterial {
            color: Vec4::new(0.012, 0.004, 0.028, 0.74),
            region: body.region,
            size: Vec4::new(size.x, size.y, width, height),
            cast: Vec4::new(reach.x, reach.y, origin.x, origin.y),
            image: body.image.clone(),
        };
        if materials.get(handle).is_some_and(|m| {
            m.region != current.region
                || m.size != current.size
                || m.cast != current.cast
                || m.image != current.image
        }) && let Some(mut material) = materials.get_mut(handle)
        {
            *material = current;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Stage;

    #[test]
    fn shadow_starts_at_the_feet_and_follows_the_pose() {
        let mut app = App::new();
        app.init_resource::<Assets<HitFlashMaterial>>()
            .init_resource::<Assets<ShadowMaterial>>()
            .insert_resource(BattleView {
                stage: Some(Stage {
                    size: Vec2::new(1600., 900.),
                    ..default()
                }),
            })
            .add_systems(Update, follow);
        let region = Vec4::new(0.5, 0.25, 0.2, 0.3);
        let body = app
            .world_mut()
            .resource_mut::<Assets<HitFlashMaterial>>()
            .add(HitFlashMaterial {
                region,
                ..default()
            });
        let handle = app
            .world_mut()
            .resource_mut::<Assets<ShadowMaterial>>()
            .add(ShadowMaterial::default());
        let actor = app
            .world_mut()
            .spawn((
                Combatant::Opponent,
                MaterialNode(body),
                Node {
                    left: px(900),
                    bottom: px(300),
                    width: px(200),
                    height: px(380),
                    ..default()
                },
                UiTransform::from_xy(px(14), px(-3)),
            ))
            .id();
        let shadow = app
            .world_mut()
            .spawn((
                CastShadow(Combatant::Opponent),
                MaterialNode(handle.clone()),
                Node::default(),
            ))
            .id();
        for left in [900., 940.] {
            app.world_mut().get_mut::<Node>(actor).unwrap().left = px(left);
            app.update();
            let node = app.world().get::<Node>(shadow).unwrap();
            let material = app
                .world()
                .resource::<Assets<ShadowMaterial>>()
                .get(&handle)
                .unwrap();
            let (Val::Px(x), Val::Px(bottom), Val::Px(height)) =
                (node.left, node.bottom, node.height)
            else {
                panic!("shadow has no size")
            };
            assert!((x + material.cast.z - left).abs() < 0.01);
            assert!((bottom + height - material.cast.w - 300.).abs() < 0.01);
            assert_eq!(material.region, region);
        }
        let motion = app.world().get::<UiTransform>(shadow).unwrap().translation;
        assert_eq!(motion, Val2::px(14., 0.));
    }

    #[test]
    fn shadow_shader_parses_and_validates() {
        let shader = include_str!("cast_shadow.wesl").replace(
            "import bevy_ui_render::ui_vertex_output::UiVertexOutput;",
            "struct UiVertexOutput { @builtin(position) position: vec4<f32>, @location(0) uv: vec2<f32> };");
        let module = naga::front::wgsl::parse_str(&shader).unwrap();
        naga::valid::Validator::new(
            naga::valid::ValidationFlags::all(),
            naga::valid::Capabilities::all(),
        )
        .validate(&module)
        .unwrap();
    }
}
