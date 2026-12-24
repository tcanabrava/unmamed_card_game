//! Bevelled Platonic dice, with flat-shaded faces and an antialiased numeral atlas.
use bevy::prelude::*;
use bevy::{
    asset::RenderAssetUsages,
    mesh::{Indices, PrimitiveTopology},
};
use std::collections::BTreeMap;

#[derive(Clone, Debug)]
pub struct DieFace {
    pub number: u32,
    pub normal: Vec3,
    pub right: Vec3,
    pub up: Vec3,
    corners: Vec<usize>,
}
pub struct DieGeometry {
    pub mesh: Mesh,
    pub atlas: Image,
    pub faces: Vec<DieFace>,
    pub rims: BTreeMap<u32, Mesh>,
}
fn vertices(sides: u32) -> Vec<Vec3> {
    let phi = (1. + 5.0_f32.sqrt()) / 2.;
    let mut result = Vec::new();
    if sides == 4 {
        result = vec![
            Vec3::new(1., 1., 1.),
            Vec3::new(1., -1., -1.),
            Vec3::new(-1., 1., -1.),
            Vec3::new(-1., -1., 1.),
        ];
    }
    if sides == 6 || sides == 12 {
        for x in [-1., 1.] {
            for y in [-1., 1.] {
                for z in [-1., 1.] {
                    result.push(Vec3::new(x, y, z));
                }
            }
        }
    }
    if sides == 8 {
        result = vec![Vec3::X, -Vec3::X, Vec3::Y, -Vec3::Y, Vec3::Z, -Vec3::Z];
    }
    if sides == 12 || sides == 20 {
        let a = if sides == 12 { 1. / phi } else { 1. };
        for x in [-a, a] {
            for y in [-phi, phi] {
                result.extend([
                    Vec3::new(0., x, y),
                    Vec3::new(x, y, 0.),
                    Vec3::new(y, 0., x),
                ]);
            }
        }
    }
    for v in &mut result {
        *v = v.normalize() * 1.2;
    }
    result
}
fn basis(n: Vec3) -> (Vec3, Vec3) {
    let reference = if n.y.abs() > 0.95 { Vec3::Z } else { Vec3::Y };
    let up = (reference - n * reference.dot(n)).normalize();
    (up.cross(n), up)
}
fn order(points: &mut [Vec3], normal: Vec3) {
    let centre = points.iter().copied().sum::<Vec3>() / points.len() as f32;
    let (u, v) = basis(normal);
    points.sort_by(|a, b| {
        let a = *a - centre;
        let b = *b - centre;
        a.dot(v)
            .atan2(a.dot(u))
            .total_cmp(&b.dot(v).atan2(b.dot(u)))
    });
}
fn hull(v: &[Vec3]) -> Vec<DieFace> {
    let mut faces: Vec<DieFace> = Vec::new();
    for a in 0..v.len() {
        for b in a + 1..v.len() {
            for c in b + 1..v.len() {
                let cross = (v[b] - v[a]).cross(v[c] - v[a]);
                if cross.length_squared() < 1e-8 {
                    continue;
                }
                let mut n = cross.normalize();
                let mut d = n.dot(v[a]);
                if v.iter().all(|p| n.dot(*p) >= d - 1e-4) {
                    n = -n;
                    d = -d;
                }
                if d < 0.
                    || v.iter().any(|p| n.dot(*p) > d + 1e-4)
                    || faces.iter().any(|f| f.normal.dot(n) > 0.9999)
                {
                    continue;
                }
                let (right, up) = basis(n);
                let mut corners: Vec<_> = v
                    .iter()
                    .enumerate()
                    .filter(|(_, p)| (n.dot(**p) - d).abs() < 1e-4)
                    .map(|(i, _)| i)
                    .collect();
                let centre = corners.iter().map(|&i| v[i]).sum::<Vec3>() / corners.len() as f32;
                corners.sort_by(|&a, &b| {
                    let a = v[a] - centre;
                    let b = v[b] - centre;
                    a.dot(up)
                        .atan2(a.dot(right))
                        .total_cmp(&b.dot(up).atan2(b.dot(right)))
                });
                // A D4 rests on one of the triangle's edges. Point the top
                // of each numeral at a corner so it can land upright.
                let (right, up) = if v.len() == 4 {
                    let up = (v[corners[0]] - centre).normalize();
                    (up.cross(n), up)
                } else {
                    (right, up)
                };
                faces.push(DieFace {
                    number: 0,
                    normal: n,
                    right,
                    up,
                    corners,
                });
            }
        }
    }
    faces.sort_by(|a, b| {
        a.normal
            .x
            .total_cmp(&b.normal.x)
            .then(a.normal.y.total_cmp(&b.normal.y))
            .then(a.normal.z.total_cmp(&b.normal.z))
    });
    let mut number = 1;
    for i in 0..faces.len() {
        if faces[i].number != 0 {
            continue;
        }
        faces[i].number = number;
        if let Some(other) =
            (0..faces.len()).find(|&j| faces[j].normal.dot(faces[i].normal) < -0.9999)
        {
            faces[other].number = faces.len() as u32 + 1 - number;
        }
        number += 1;
    }
    faces
}
struct MeshWriter {
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    uvs: Vec<[f32; 2]>,
    indices: Vec<u32>,
    cols: u32,
}
impl MeshWriter {
    fn finish(self) -> Mesh {
        let mut mesh = Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::default(),
        );
        mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, self.positions);
        mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, self.normals);
        mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, self.uvs);
        mesh.insert_indices(Indices::U32(self.indices));
        mesh
    }

    fn polygon(&mut self, points: &[Vec3], n: Vec3, tile: u32, frame: Option<(Vec3, Vec3)>) {
        let mut points = points.to_vec();
        order(&mut points, n);
        let centre = points.iter().copied().sum::<Vec3>() / points.len() as f32;
        let (right, up) = frame.unwrap_or_else(|| basis(n));
        let radius = points
            .iter()
            .map(|p| (*p - centre).length())
            .fold(0., f32::max);
        // Place numbers inside the incircle, keeping them off the bevels.
        let uv_scale = 0.47;
        let start = self.positions.len() as u32;
        for p in &points {
            let delta = *p - centre;
            let x = if frame.is_some() {
                0.5 + delta.dot(right) / radius * uv_scale
            } else {
                0.04
            };
            let y = if frame.is_some() {
                0.5 - delta.dot(up) / radius * uv_scale
            } else {
                0.04
            };
            // Each numbered face stays inside its own atlas tile.
            let x = x.clamp(0.01, 0.99);
            let y = y.clamp(0.01, 0.99);
            self.positions.push(p.to_array());
            self.normals.push(n.to_array());
            self.uvs.push([
                ((tile % self.cols) as f32 + x) / self.cols as f32,
                ((tile / self.cols) as f32 + y) / self.cols as f32,
            ]);
        }
        for i in 1..points.len() - 1 {
            self.indices
                .extend([start, start + i as u32, start + i as u32 + 1]);
        }
    }
}
pub fn generate(sides: u32) -> DieGeometry {
    assert!([4, 6, 8, 12, 20].contains(&sides));
    let v = vertices(sides);
    let faces = hull(&v);
    assert_eq!(faces.len(), sides as usize);
    let cols = ((sides + 1) as f32).sqrt().ceil() as u32;
    let mut mesh = MeshWriter {
        positions: vec![],
        normals: vec![],
        uvs: vec![],
        indices: vec![],
        cols,
    };
    let inset: Vec<Vec<Vec3>> = faces
        .iter()
        .map(|f| {
            let centre = f.corners.iter().map(|&i| v[i]).sum::<Vec3>() / f.corners.len() as f32;
            f.corners
                .iter()
                .map(|&i| v[i].lerp(centre, 0.055) - f.normal * 0.025)
                .collect()
        })
        .collect();
    let point = |f: usize, vertex: usize| {
        inset[f][faces[f].corners.iter().position(|&v| v == vertex).unwrap()]
    };
    let mut edges: BTreeMap<(usize, usize), Vec<usize>> = BTreeMap::new();
    for (i, f) in faces.iter().enumerate() {
        mesh.polygon(&inset[i], f.normal, f.number - 1, Some((f.right, f.up)));
        for j in 0..f.corners.len() {
            let a = f.corners[j];
            let b = f.corners[(j + 1) % f.corners.len()];
            edges.entry((a.min(b), a.max(b))).or_default().push(i);
        }
    }
    for ((a, b), fs) in edges {
        assert_eq!(fs.len(), 2);
        let [f, g] = [fs[0], fs[1]];
        mesh.polygon(
            &[point(f, a), point(f, b), point(g, a), point(g, b)],
            (faces[f].normal + faces[g].normal).normalize(),
            sides,
            None,
        );
    }
    for (vertex, p) in v.iter().enumerate() {
        let points: Vec<_> = faces
            .iter()
            .enumerate()
            .filter(|(_, f)| f.corners.contains(&vertex))
            .map(|(f, _)| point(f, vertex))
            .collect();
        mesh.polygon(&points, p.normalize(), sides, None);
    }
    let mut rims = BTreeMap::new();
    for (i, face) in faces.iter().enumerate() {
        let points = &inset[i];
        let centre = points.iter().copied().sum::<Vec3>() / points.len() as f32;
        let mut ring = MeshWriter {
            positions: vec![],
            normals: vec![],
            uvs: vec![],
            indices: vec![],
            cols: 1,
        };
        for j in 0..points.len() {
            let a = points[j] - centre;
            let b = points[(j + 1) % points.len()] - centre;
            let lift = centre + face.normal * 0.004;
            ring.polygon(
                &[
                    lift + a * 0.98,
                    lift + b * 0.98,
                    lift + b * 0.91,
                    lift + a * 0.91,
                ],
                face.normal,
                0,
                None,
            );
        }
        rims.insert(face.number, ring.finish());
    }
    let output = mesh.finish();
    DieGeometry {
        mesh: output,
        rims,
        atlas: crate::labels::atlas(sides, cols),
        faces,
    }
}
/// Rest on a face, orienting the result and its text toward the camera.
pub fn result_rotation(faces: &[DieFace], value: u32, camera_rotation: Quat) -> Quat {
    let f = faces
        .iter()
        .find(|f| f.number == value)
        .expect("valid die result");
    if faces.len() == 4 {
        // A tetrahedron has no opposite face. Rest it on another face rather
        // than balancing on a vertex, with the result facing the camera.
        let toward_camera = camera_rotation * Vec3::Z;
        let desired_yaw = toward_camera.x.atan2(toward_camera.z);
        return faces
            .iter()
            .filter(|base| base.number != value)
            .map(|base| {
                let rest = Quat::from_rotation_arc(base.normal, -Vec3::Y);
                let normal = rest * f.normal;
                let rotation = Quat::from_rotation_y(desired_yaw - normal.x.atan2(normal.z)) * rest;
                let readability = (rotation * f.up).dot(camera_rotation * Vec3::Y);
                (rotation, readability)
            })
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .unwrap()
            .0;
    }
    let camera_up = camera_rotation * Vec3::Y;
    let projected = Vec3::new(camera_up.x, 0., camera_up.z);
    let up = if projected.length_squared() > 1e-5 {
        projected.normalize()
    } else {
        -Vec3::Z
    };
    let up = Quat::from_rotation_y(0.4) * up;
    let normal = Vec3::Y;
    let right = up.cross(normal);
    Quat::from_mat3(&Mat3::from_cols(right, up, normal))
        * Quat::from_mat3(&Mat3::from_cols(f.right, f.up, f.normal)).inverse()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn all_five_solids_are_closed_numbered_and_orient_every_result_toward_the_viewer() {
        for sides in [4, 6, 8, 12, 20] {
            let v = vertices(sides);
            let faces = hull(&v);
            assert_eq!(faces.len(), sides as usize);
            let mut numbers: Vec<_> = faces.iter().map(|f| f.number).collect();
            numbers.sort();
            assert_eq!(numbers, (1..=sides).collect::<Vec<_>>());
            let mut edges = BTreeMap::new();
            for f in &faces {
                assert_eq!(
                    f.corners.len(),
                    match sides {
                        6 => 4,
                        12 => 5,
                        _ => 3,
                    }
                );
                if sides != 4 {
                    let opposite = faces
                        .iter()
                        .find(|g| g.normal.dot(f.normal) < -0.9999)
                        .unwrap();
                    assert_eq!(f.number + opposite.number, sides + 1);
                }
                let rotation = result_rotation(&faces, f.number, Quat::IDENTITY);
                if sides == 4 {
                    assert!(
                        faces
                            .iter()
                            .any(|face| (rotation * face.normal).dot(-Vec3::Y) > 0.999)
                    );
                    assert!((rotation * f.normal).dot(Vec3::Z) > 0.9);
                    assert!((rotation * f.up).dot(Vec3::Y) > 0.94);
                    assert!((rotation * f.right).dot(Vec3::X) > 0.999);
                } else {
                    assert!((rotation * f.normal).dot(Vec3::Y) > 0.999);
                    assert!((rotation * f.up).dot(-Vec3::Z) > 0.9);
                }
                for i in 0..f.corners.len() {
                    let a = f.corners[i];
                    let b = f.corners[(i + 1) % f.corners.len()];
                    *edges.entry((a.min(b), a.max(b))).or_insert(0) += 1;
                }
            }
            assert!(edges.values().all(|&count| count == 2));
            assert_eq!(v.len() as i32 - edges.len() as i32 + faces.len() as i32, 2);
            let geometry = generate(sides);
            assert!(geometry.mesh.count_vertices() > v.len());
        }
    }
}
