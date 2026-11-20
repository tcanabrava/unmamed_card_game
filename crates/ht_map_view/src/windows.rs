//! Warm facade lights, batched with the buildings that carry them.
use bevy::prelude::*;
use ht_terrain::baked::BakedMesh;

#[derive(Component)]
pub(crate) struct LitWindows;

pub(crate) fn mesh(buildings: &BakedMesh) -> Option<Mesh> {
    let mut positions = Vec::new();
    let mut normals = Vec::new();
    for &(start, end) in &buildings.buildings {
        let mut walls: [Option<(f32, Vec3, Vec3, Vec3, Vec3)>; 4] = [None; 4];
        let range = start as usize..end as usize;
        let triangles = buildings.positions[range.clone()].chunks_exact(3);
        let face_normals = buildings.normals[range].iter().step_by(3);
        for (triangle, &normal) in triangles.zip(face_normals) {
            let normal = Vec3::from(normal);
            if normal.z.abs() > 0.05 || normal.truncate().length_squared() < 0.9 {
                continue;
            }
            let [a, b, c] = std::array::from_fn(|j| Vec3::from(triangle[j]));
            let area = (b - a).cross(c - a).length();
            let axis = if normal.x.abs() > normal.y.abs() {
                0
            } else {
                1
            };
            let side = axis * 2 + usize::from(normal[axis] < 0.);
            if walls[side].is_none_or(|(best, ..)| area > best) {
                walls[side] = Some((area, a, b, c, normal));
            }
        }
        for (area, a, b, c, normal) in walls.into_iter().flatten() {
            let longest = a.distance(b).max(b.distance(c)).max(c.distance(a));
            // Keep the pane inside the triangle, even on narrow wall fragments.
            let radius = (area / (longest.max(f32::EPSILON) * 3.) * 0.68).min(3.0);
            if radius < 0.65 {
                continue;
            }
            let centre = (a + b + c) / 3. + normal * 0.08;
            let right = Vec3::Z.cross(normal).normalize() * radius;
            let up = Vec3::Z * radius * 0.72;
            let [bl, br, tr, tl] = [
                centre - right - up,
                centre + right - up,
                centre + right + up,
                centre - right + up,
            ];
            positions.extend([bl, br, tr, bl, tr, tl].map(|vertex| vertex.to_array()));
            normals.extend([normal.to_array(); 6]);
        }
    }
    if positions.is_empty() {
        return None;
    }
    let mut mesh = Mesh::new(
        bevy::mesh::PrimitiveTopology::TriangleList,
        bevy::asset::RenderAssetUsages::RENDER_WORLD,
    );
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals);
    Some(mesh)
}

pub(crate) fn update_visibility(
    lighting: Res<crate::MapLighting>,
    batches: Query<Ref<crate::RouteBuildings>>,
    mut windows: Query<(&ChildOf, &mut Visibility, Ref<LitWindows>)>,
) {
    for (parent, mut visibility, windows) in &mut windows {
        let Ok(batch) = batches.get(parent.parent()) else {
            continue;
        };
        if lighting.is_changed() || windows.is_added() || batch.is_changed() {
            // Illuminated panes should disappear with walls cleared for a route.
            let visible = lighting.city_lights && !batch.mask.contains(&true);
            visibility.set_if_neq(if visible {
                Visibility::Inherited
            } else {
                Visibility::Hidden
            });
        }
    }
}
