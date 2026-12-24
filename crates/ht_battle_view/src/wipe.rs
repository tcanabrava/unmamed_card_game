//! A host-driven curtain between the stage and the hand. The host chooses
//! when to replace the scene and whether to run a transition at all.
use super::{BattleFeedbackSystems, Combatant};
use bevy::{prelude::*, render::render_resource::AsBindGroup, shader::ShaderRef};

#[derive(Resource, Default, PartialEq)]
pub struct StageWipe {
    /// 0 is clear, 1 covers both halves of the stage.
    pub cover: f32,
    /// Distance from each actor's standing position, in pixels.
    pub entry_offset: f32,
    pub top: f32,
}

#[derive(Component)]
pub(crate) struct FootShadow(pub Combatant);

#[derive(Asset, AsBindGroup, TypePath, Debug, Clone)]
struct Ink {
    #[uniform(0)]
    progress: Vec4,
}

impl UiMaterial for Ink {
    fn fragment_shader() -> ShaderRef {
        "embedded://ht_battle_view/wipe.wesl".into()
    }
}

pub(super) fn install(app: &mut App) {
    bevy::asset::embedded_asset!(app, "wipe.wesl");
    app.add_plugins(UiMaterialPlugin::<Ink>::default())
        .init_resource::<StageWipe>()
        .add_systems(Startup, setup)
        .add_systems(Update, draw.after(BattleFeedbackSystems));
}

fn setup(mut commands: Commands, mut ink: ResMut<Assets<Ink>>) {
    // Warm up the material before the first encounter without covering the city.
    commands.spawn((
        MaterialNode(ink.add(Ink {
            progress: Vec4::ZERO,
        })),
        GlobalZIndex(9),
        Pickable::IGNORE,
        Node {
            position_type: PositionType::Absolute,
            width: px(1.),
            height: px(1.),
            ..default()
        },
    ));
}

fn draw(
    wipe: Res<StageWipe>,
    mut ink: ResMut<Assets<Ink>>,
    mut curtain: Single<(&MaterialNode<Ink>, &mut Node)>,
    mut actors: Query<(&Combatant, &mut UiTransform)>,
    mut shadows: Query<(&FootShadow, &mut UiTransform), Without<Combatant>>,
) {
    if !wipe.is_changed() && wipe.entry_offset == 0. {
        return;
    }
    let (material, node) = &mut *curtain;
    if let Some(mut material) = ink.get_mut(&material.0) {
        material.progress.x = wipe.cover;
    }
    node.top = px(wipe.top);
    node.width = if wipe.cover > 0. {
        percent(100.)
    } else {
        px(1.)
    };
    node.height = if wipe.cover > 0. { Val::Auto } else { px(1.) };
    node.bottom = px(0.);

    // Feedback writes actor recoil first. The entrance never overlaps an attack.
    let offset = |actor: Combatant| match actor {
        Combatant::Player => -wipe.entry_offset,
        Combatant::Opponent => wipe.entry_offset,
    };
    if wipe.entry_offset > 0. {
        for (actor, mut transform) in &mut actors {
            transform.translation.x = px(offset(*actor));
        }
    }
    for (shadow, mut transform) in &mut shadows {
        transform.translation.x = px(offset(shadow.0));
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn wipe_shader_parses_and_validates() {
        let shader = include_str!("wipe.wesl").replace(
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
