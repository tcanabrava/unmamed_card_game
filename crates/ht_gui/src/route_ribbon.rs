//! The chosen route as an inked ribbon with chevrons marching towards the
//! destination. It unrolls from the pawn when a stop is chosen, and the pawn
//! rolls it up while walking. The host only says which path to show.
use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use bevy::render::render_resource::AsBindGroup;
use bevy::shader::ShaderRef;
use ht_map_view::{CameraControl, Exploration};

/// Half the ribbon with its glow, in screen pixels at the camera's focus.
const HALF_WIDTH: f32 = 16.;
/// Height above the street, in map units.
const LIFT: f32 = 5.;
const UNROLL_SECONDS: f32 = 0.45;
/// The ribbon starts beside the pawn's base, not between its feet.
const CLEARANCE: f32 = 24.;
const FLOW: f32 = 34.;
/// Longest straight piece, in map units, so fog cuts the ribbon cleanly.
const STEP: f32 = 8.;

/// What to show. `show` starts the unrolling; `follow` hides what has been
/// walked already.
#[derive(Resource, Default)]
pub(crate) struct RouteRibbon {
    path: Vec<Vec3>,
    lengths: Vec<f32>,
    color: Color,
    age: f32,
    tail: f32,
    revision: u64,
}

impl RouteRibbon {
    pub fn show(&mut self, path: Vec<Vec3>, color: Color) {
        self.path = resample(&smooth(path));
        self.lengths = vec![0.];
        for pair in self.path.windows(2) {
            self.lengths
                .push(self.lengths.last().unwrap() + pair[0].distance(pair[1]));
        }
        self.color = color;
        self.age = 0.;
        self.tail = 0.;
        self.revision += 1;
    }

    pub fn clear(&mut self) {
        if !self.path.is_empty() {
            self.path.clear();
            self.lengths.clear();
            self.revision += 1;
        }
    }

    /// Rolls the ribbon up to the walker. It never unrolls again, and only
    /// looks a little ahead so crossing streets cannot skip a loop.
    pub fn follow(&mut self, walker: Vec3) {
        const AHEAD: f32 = 120.;
        let nearest = self
            .path
            .iter()
            .zip(&self.lengths)
            .filter(|(_, at)| (self.tail..=self.tail + AHEAD).contains(*at))
            .min_by(|a, b| {
                let distance = |p: &Vec3| p.truncate().distance_squared(walker.truncate());
                distance(a.0).total_cmp(&distance(b.0))
            });
        if let Some((_, &at)) = nearest {
            self.tail = at;
        }
    }
}

/// Drops wobbles from the map data, then rounds the remaining corners.
fn smooth(path: Vec<Vec3>) -> Vec<Vec3> {
    let mut points: Vec<Vec3> = Vec::new();
    let last = path.last().copied();
    for point in path {
        if points.last().is_none_or(|p| p.distance(point) > 3.) {
            points.push(point);
        }
    }
    if let Some(last) = last
        && points.len() > 1
    {
        *points.last_mut().unwrap() = last;
    }
    for _ in 0..3 {
        if points.len() < 3 {
            break;
        }
        let mut next = vec![points[0]];
        for pair in points.windows(2) {
            next.push(pair[0].lerp(pair[1], 0.25));
            next.push(pair[0].lerp(pair[1], 0.75));
        }
        next.push(*points.last().unwrap());
        points = next;
    }
    points
}

fn resample(path: &[Vec3]) -> Vec<Vec3> {
    let mut points: Vec<Vec3> = path.first().copied().into_iter().collect();
    for pair in path.windows(2) {
        let pieces = (pair[0].distance(pair[1]) / STEP).ceil().max(1.) as usize;
        points.extend((1..=pieces).map(|i| pair[0].lerp(pair[1], i as f32 / pieces as f32)));
    }
    points
}

/// A flat strip along `path`; `zoom` is map units per screen pixel.
fn strip(path: &[Vec3], lengths: &[f32], zoom: f32, known: impl Fn(Vec2) -> bool) -> Mesh {
    let mut positions = Vec::with_capacity(path.len() * 2);
    let mut uvs = Vec::with_capacity(path.len() * 2);
    let mut colors = Vec::with_capacity(path.len() * 2);
    let direction = |a: Vec3, b: Vec3| (b - a).truncate().normalize_or_zero();
    let mut along = Vec2::X;
    for (i, &point) in path.iter().enumerate() {
        let before = direction(path[i.saturating_sub(1)], point);
        let after = direction(point, path[(i + 1).min(path.len() - 1)]);
        along = (before + after).try_normalize().unwrap_or(along);
        // Widen corners so the ribbon keeps its width, up to a limit.
        let turn = if after == Vec2::ZERO { before } else { after };
        let width = HALF_WIDTH * zoom / along.dot(turn).clamp(0.6, 1.);
        let alpha = f32::from(known(point.truncate()));
        for side in [-1., 1.] {
            let across = (Vec2::new(along.y, -along.x) * side * width).extend(LIFT);
            positions.push((point + across).to_array());
            uvs.push([side, lengths[i] / zoom]);
            colors.push([1., 1., 1., alpha]);
        }
    }
    let quads = path.len().saturating_sub(1) as u32;
    let indices = (0..quads)
        .flat_map(|i| [0, 1, 2, 2, 1, 3].map(|corner| i * 2 + corner))
        .collect();
    let normals = vec![[0., 0., 1.]; positions.len()];
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
        .with_inserted_indices(Indices::U32(indices))
}

#[derive(Asset, AsBindGroup, TypePath, Debug, Clone)]
pub(crate) struct RibbonMaterial {
    #[uniform(0)]
    color: LinearRgba,
    #[uniform(0)]
    span: Vec4,
}

impl Material for RibbonMaterial {
    fn fragment_shader() -> ShaderRef {
        "embedded://ht_gui/route_ribbon.wesl".into()
    }
    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Blend
    }
    /// Sorts after the fog plane, so its edge does not flicker while panning.
    fn depth_bias(&self) -> f32 {
        10_000.
    }
    fn enable_prepass() -> bool {
        false
    }
    fn enable_shadows() -> bool {
        false
    }
}

pub(crate) struct RouteRibbonPlugin;
impl Plugin for RouteRibbonPlugin {
    fn build(&self, app: &mut App) {
        bevy::asset::embedded_asset!(app, "route_ribbon.wesl");
        app.add_plugins(MaterialPlugin::<RibbonMaterial>::default())
            .init_resource::<RouteRibbon>();
    }
}

#[derive(Component)]
pub(crate) struct Ribbon;

#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_ribbon(
    mut commands: Commands,
    time: Res<Time>,
    cam: Res<CameraControl>,
    exploration: Res<Exploration>,
    reduced: Option<Res<ht_battle_view::ReducedMotion>>,
    mut route: ResMut<RouteRibbon>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<RibbonMaterial>>,
    drawn: Query<(Entity, &MeshMaterial3d<RibbonMaterial>), With<Ribbon>>,
    mut built: Local<Option<(u64, u64, f32)>>,
) {
    if route.path.len() < 2 {
        *built = None;
        for (entity, _) in &drawn {
            commands.entity(entity).despawn();
        }
        return;
    }
    let reduced = reduced.is_some_and(|r| r.0);
    route.age += time.delta_secs();
    let unroll = if reduced {
        1.
    } else {
        EaseFunction::CubicOut.sample_clamped(route.age / UNROLL_SECONDS)
    };
    let zoom = cam.zoom.max(0.01);
    let length = route.lengths.last().unwrap() / zoom;
    let material = RibbonMaterial {
        color: route.color.to_linear(),
        span: Vec4::new(
            route.tail / zoom + CLEARANCE,
            length * unroll,
            if reduced { 0. } else { FLOW },
            1. - unroll,
        ),
    };
    let key = (route.revision, exploration.revision, zoom);
    let same = built.is_some_and(|(route, fog, at)| {
        (route, fog) == (key.0, key.1) && (at / zoom - 1.).abs() < 0.001
    });
    if same && let Ok((_, handle)) = drawn.single() {
        let differs = materials
            .get(&handle.0)
            .is_some_and(|m| m.span != material.span || m.color != material.color);
        if differs && let Some(mut current) = materials.get_mut(&handle.0) {
            *current = material;
        }
        return;
    }
    *built = Some(key);
    for (entity, _) in &drawn {
        commands.entity(entity).despawn();
    }
    let mesh = strip(&route.path, &route.lengths, zoom, |p| exploration.known(p));
    commands.spawn((
        Ribbon,
        Mesh3d(meshes.add(mesh)),
        MeshMaterial3d(materials.add(material)),
        Pickable::IGNORE,
    ));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn corner() -> RouteRibbon {
        let mut ribbon = RouteRibbon::default();
        ribbon.show(
            vec![Vec3::ZERO, Vec3::new(100., 0., 0.), Vec3::new(100., 100., 0.)],
            Color::WHITE,
        );
        ribbon
    }

    #[test]
    fn rounding_keeps_the_ends_and_stays_near_the_street() {
        let ribbon = corner();
        assert_eq!(ribbon.path[0], Vec3::ZERO);
        assert_eq!(*ribbon.path.last().unwrap(), Vec3::new(100., 100., 0.));
        for p in &ribbon.path {
            let off = p.y.abs().min((p.x - 100.).abs());
            assert!(off < 20., "{p} left the street");
        }
        for pair in ribbon.path.windows(2) {
            assert!(pair[0].distance(pair[1]) <= STEP + 0.01);
        }
    }

    #[test]
    fn the_walker_rolls_the_ribbon_up_and_never_unrolls_it() {
        let mut ribbon = corner();
        ribbon.follow(Vec3::new(50., 0., 4.));
        let halfway = ribbon.tail;
        assert!((halfway - 50.).abs() < STEP);
        ribbon.follow(Vec3::ZERO);
        assert!(ribbon.tail >= halfway);
        ribbon.follow(Vec3::new(100., 60., 0.));
        assert!(ribbon.tail > halfway);
    }

    #[test]
    fn unexplored_streets_stay_hidden_and_width_follows_the_zoom() {
        use bevy::mesh::VertexAttributeValues as Values;
        let ribbon = corner();
        for zoom in [0.5, 2.] {
            let mesh = strip(&ribbon.path, &ribbon.lengths, zoom, |p| p.x < 50.);
            let Some(Values::Float32x3(at)) = mesh.attribute(Mesh::ATTRIBUTE_POSITION) else {
                panic!()
            };
            let Some(Values::Float32x4(colors)) = mesh.attribute(Mesh::ATTRIBUTE_COLOR) else {
                panic!()
            };
            let width = Vec3::from(at[0]).distance(Vec3::from(at[1]));
            assert!((width - 2. * HALF_WIDTH * zoom).abs() < 0.01);
            assert_eq!(colors.first().unwrap()[3], 1.);
            assert_eq!(colors.last().unwrap()[3], 0.);
        }
    }
}
