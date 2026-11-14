//! Animate route clearance without changing surface geometry or recomputing normals.
use bevy::asset::RenderAssetUsages;
use bevy::prelude::*;
use ht_terrain::baked::BakedMesh;
const CLEAR_ALPHA: f32 = 0.18;

#[derive(Component)]
pub struct RouteBuildings {
    pub baked: BakedMesh,
    pub mask: Vec<bool>,
    colors: Vec<[f32; 4]>,
    opaque: Handle<Mesh>,
    faded: Handle<Mesh>,
    alpha: Vec<f32>,
    partition: Vec<bool>,
}
impl RouteBuildings {
    pub fn new(
        baked: BakedMesh,
        colors: Vec<[f32; 4]>,
        opaque: Handle<Mesh>,
        faded: Handle<Mesh>,
    ) -> Self {
        let count = baked.buildings.len();
        Self {
            baked,
            colors,
            opaque,
            faded,
            mask: vec![false; count],
            alpha: vec![1.; count],
            partition: vec![false; count],
        }
    }
}
fn advance(current: f32, target: f32, dt: f32) -> f32 {
    let next = current + (target - current) * (1. - (-10. * dt.max(0.)).exp());
    if (target - next).abs() < 0.0015 {
        target
    } else {
        next
    }
}
#[derive(Default)]
struct MeshPart {
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    colors: Vec<[f32; 4]>,
}
fn split(batch: &RouteBuildings, partition: &[bool]) -> [MeshPart; 2] {
    let mut result = [MeshPart::default(), MeshPart::default()];
    for (i, &(start, end)) in batch.baked.buildings.iter().enumerate() {
        let target = &mut result[usize::from(partition[i])];
        let range = start as usize..end as usize;
        target
            .positions
            .extend_from_slice(&batch.baked.positions[range.clone()]);
        target
            .normals
            .extend_from_slice(&batch.baked.normals[range.clone()]);
        target
            .colors
            .extend(batch.colors[range].iter().map(|color| {
                let mut color = *color;
                color[3] *= batch.alpha[i];
                color
            }));
    }
    result
}
pub fn animate_route_buildings(
    time: Res<Time>,
    mut batches: Query<&mut RouteBuildings>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    for mut batch in &mut batches {
        let mut changed = false;
        for i in 0..batch.alpha.len() {
            let target = if batch.mask[i] { CLEAR_ALPHA } else { 1. };
            let next = advance(batch.alpha[i], target, time.delta_secs());
            changed |= next != batch.alpha[i];
            batch.alpha[i] = next;
        }
        if !changed {
            continue;
        }
        let partition: Vec<_> = batch.alpha.iter().map(|a| *a < 1.).collect();
        if partition != batch.partition {
            let parts = split(&batch, &partition);
            for (handle, part) in [&batch.opaque, &batch.faded].into_iter().zip(parts) {
                if let Some(mut mesh) = meshes.get_mut(handle) {
                    *mesh = city_mesh(&part.positions, &part.normals, &part.colors);
                }
            }
            batch.partition = partition;
        } else if let Some(mut mesh) = meshes.get_mut(&batch.faded) {
            // Keep position/normal buffers stable throughout the transition.
            let mut colors = Vec::new();
            for (i, &(start, end)) in batch
                .baked
                .buildings
                .iter()
                .enumerate()
                .filter(|(i, _)| batch.partition[*i])
            {
                colors.extend(
                    batch.colors[start as usize..end as usize]
                        .iter()
                        .map(|color| {
                            let mut color = *color;
                            color[3] *= batch.alpha[i];
                            color
                        }),
                );
            }
            if !colors.is_empty() {
                mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors);
            }
        }
    }
}
pub fn empty_city_mesh() -> Mesh {
    city_mesh(&[], &[], &[])
}
pub fn city_mesh(positions: &[[f32; 3]], normals: &[[f32; 3]], colors: &[[f32; 4]]) -> Mesh {
    // A zero-area triangle keeps persistent empty batches valid for the renderer.
    if positions.is_empty() {
        return city_mesh(&[[0.; 3]; 3], &[[0., 0., 1.]; 3], &[[0.; 4]; 3]);
    }
    let mut mesh = Mesh::new(
        bevy::mesh::PrimitiveTopology::TriangleList,
        RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
    );
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions.to_vec());
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals.to_vec());
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors.to_vec());
    mesh
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fading_can_reverse_without_snapping_and_settles_exactly() {
        let down = advance(1., CLEAR_ALPHA, 0.05);
        assert!(down > CLEAR_ALPHA && down < 1.);
        let up = advance(down, 1., 0.05);
        assert!(up > down && up < 1.);
        let mut alpha = up;
        for _ in 0..200 {
            alpha = advance(alpha, 1., 1. / 60.);
        }
        assert_eq!(alpha, 1.);
    }
    #[test]
    fn partitioning_preserves_baked_wall_and_roof_normals_and_rgb() {
        let baked = BakedMesh {
            buildings: vec![(0, 3), (3, 6)],
            positions: vec![[1., 2., 3.]; 6],
            normals: vec![
                [1., 0., 0.],
                [1., 0., 0.],
                [1., 0., 0.],
                [0., 0., 1.],
                [0., 0., 1.],
                [0., 0., 1.],
            ],
            palette: vec![0; 6],
        };
        let mut batch =
            RouteBuildings::new(baked, vec![[0.3, 0.5, 0.7, 1.]; 6], default(), default());
        batch.alpha[0] = 0.6;
        let parts = split(&batch, &[true, false]);
        assert_eq!(parts[0].normals, vec![[0., 0., 1.]; 3]);
        assert_eq!(parts[1].normals, vec![[1., 0., 0.]; 3]);
        assert_eq!(parts[1].colors, vec![[0.3, 0.5, 0.7, 0.6]; 3]);
        assert_eq!(parts[0].positions.len() + parts[1].positions.len(), 6);
    }
}
