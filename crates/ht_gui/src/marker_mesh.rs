//! A gabled roof gives the home token the familiar board-game house silhouette.
use crate::prelude::*;
use bevy::{asset::RenderAssetUsages, mesh::PrimitiveTopology};
pub(crate) fn house_roof() -> Mesh {
    let vertices = [
        Vec3::new(-13., -12., 0.),
        Vec3::new(13., -12., 0.),
        Vec3::new(0., -12., 11.),
        Vec3::new(-13., 12., 0.),
        Vec3::new(13., 12., 0.),
        Vec3::new(0., 12., 11.),
    ];
    let faces: &[&[usize]] = &[
        &[0, 1, 2],
        &[3, 5, 4],
        &[0, 2, 5, 3],
        &[1, 4, 5, 2],
        &[0, 3, 4, 1],
    ];
    let mut positions = vec![];
    let mut normals = vec![];
    for face in faces {
        let n = (vertices[face[1]] - vertices[face[0]])
            .cross(vertices[face[2]] - vertices[face[0]])
            .normalize();
        for i in 1..face.len() - 1 {
            for index in [face[0], face[i], face[i + 1]] {
                positions.push(vertices[index].to_array());
                normals.push(n.to_array());
            }
        }
    }
    let mut mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    );
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals);
    mesh
}
