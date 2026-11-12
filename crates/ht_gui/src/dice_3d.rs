//! A separate lit 3D scene, rendered live into the dice dialog's viewport.
use crate::dice_mesh::{self, DieFace};
use crate::prelude::*;
use bevy::{
    camera::{Exposure, RenderTarget, visibility::RenderLayers},
    render::render_resource::TextureFormat,
};
use std::collections::BTreeMap;

#[derive(Component)]
pub(crate) struct CityCamera;
#[derive(Component)]
pub(crate) struct DiceCamera;
#[derive(Component)]
pub(crate) struct DiceBody;
#[derive(Component)]
pub(crate) struct DieResult;
struct Model {
    mesh: Handle<Mesh>,
    material: Handle<StandardMaterial>,
    faces: Vec<DieFace>,
    points: Vec<Vec3>,
    rims: BTreeMap<u32, Handle<Mesh>>,
}
#[derive(Resource)]
pub(crate) struct DiceScene {
    pub image: Handle<Image>,
    models: BTreeMap<u32, Model>,
    current: u32,
    camera_rotation: Quat,
}
pub(crate) fn setup_dice_scene(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
) {
    let image = images.add(Image::new_target_texture(
        768,
        768,
        TextureFormat::Rgba8UnormSrgb,
        None,
    ));
    let mut models = BTreeMap::new();
    for sides in [6, 8, 12, 20] {
        let geometry = dice_mesh::generate(sides);
        let points = geometry
            .mesh
            .attribute(Mesh::ATTRIBUTE_POSITION)
            .unwrap()
            .as_float3()
            .unwrap()
            .iter()
            .map(|p| Vec3::from(*p))
            .collect();
        let rims = geometry
            .rims
            .into_iter()
            .map(|(number, mesh)| (number, meshes.add(mesh)))
            .collect();
        let atlas = images.add(geometry.atlas);
        models.insert(
            sides,
            Model {
                mesh: meshes.add(geometry.mesh),
                faces: geometry.faces,
                points,
                rims,
                material: materials.add(StandardMaterial {
                    base_color_texture: Some(atlas),
                    perceptual_roughness: 0.34,
                    metallic: 0.06,
                    reflectance: 0.35,
                    ..default()
                }),
            },
        );
    }
    let layer = RenderLayers::layer(1);
    commands
        .spawn((
            DiceBody,
            Mesh3d(models[&6].mesh.clone()),
            MeshMaterial3d(models[&6].material.clone()),
            Transform::default(),
            layer.clone(),
        ))
        .with_children(|parent| {
            parent.spawn((
                DieResult,
                Mesh3d(models[&6].rims[&1].clone()),
                MeshMaterial3d(materials.add(StandardMaterial {
                    base_color: Color::srgb(1., 0.72, 0.16),
                    emissive: LinearRgba::rgb(0.65, 0.35, 0.025),
                    perceptual_roughness: 0.4,
                    ..default()
                })),
                Transform::default(),
                Visibility::Hidden,
                layer.clone(),
            ));
        });
    commands.spawn((
        Mesh3d(meshes.add(Plane3d::default().mesh().size(200., 200.))),
        MeshMaterial3d(materials.add(StandardMaterial {
            base_color: Color::srgb(0.07, 0.085, 0.105),
            perceptual_roughness: 0.95,
            ..default()
        })),
        Transform::from_xyz(0., -1.3, 0.),
        layer.clone(),
    ));
    for (position, intensity, shadows) in [
        (Vec3::new(-3., 5., 4.), 500_000., true),
        (Vec3::new(4., 1., 2.), 90_000., false),
    ] {
        commands.spawn((
            PointLight {
                intensity,
                shadow_maps_enabled: shadows,
                range: 30.,
                radius: 0.8,
                ..default()
            },
            Transform::from_translation(position),
            layer.clone(),
        ));
    }
    let camera = Transform::from_translation(Vec3::new(3., 5.5, 4.).normalize() * 4.7)
        .looking_at(Vec3::new(0., -0.25, 0.), Vec3::Y);
    commands.spawn((
        DiceCamera,
        Camera3d::default(),
        Exposure { ev100: 8.0 },
        Camera {
            order: -1,
            is_active: false,
            clear_color: Color::srgb(0.07, 0.085, 0.105).into(),
            ..default()
        },
        Projection::Perspective(PerspectiveProjection {
            fov: 40.0_f32.to_radians(),
            ..default()
        }),
        RenderTarget::Image(image.clone().into()),
        Msaa::Sample4,
        camera,
        layer,
    ));
    commands.insert_resource(DiceScene {
        image,
        models,
        current: 6,
        camera_rotation: camera.rotation,
    });
}
impl DiceScene {
    pub fn pose(
        &mut self,
        sides: u32,
        value: u32,
        t: f32,
        result: (&mut Mesh3d, &mut Visibility),
        body: (
            &mut Mesh3d,
            &mut MeshMaterial3d<StandardMaterial>,
            &mut Transform,
        ),
    ) {
        let model = &self.models[&sides];
        *result.0 = Mesh3d(model.rims[&value].clone());
        *result.1 = if t >= 0.9 {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        let (mesh, material, transform) = body;
        if self.current != sides {
            *mesh = Mesh3d(model.mesh.clone());
            *material = MeshMaterial3d(model.material.clone());
            self.current = sides;
        }
        let settled = dice_mesh::result_rotation(&model.faces, value, self.camera_rotation);
        let p = (t / 0.9).clamp(0., 1.);
        let remaining = 1. - p;
        // Continuous multi-axis tumbling decelerates into the actual numbered face.
        let spin = Quat::from_euler(
            EulerRot::XYZ,
            remaining.powf(2.) * std::f32::consts::TAU * 2.,
            remaining.powf(2.) * std::f32::consts::TAU * 1.5,
            remaining.powf(2.) * std::f32::consts::TAU * 0.8,
        );
        transform.rotation = settled * spin;
        let bottom = model
            .points
            .iter()
            .map(|p| (transform.rotation * *p).y)
            .fold(f32::INFINITY, f32::min);
        transform.translation = Vec3::new(
            (p * std::f32::consts::TAU * 1.5).sin() * remaining * 0.35,
            -1.3 - bottom + 0.015 + (p * std::f32::consts::PI * 3.).sin().abs() * remaining * 0.7,
            0.,
        );
    }
}
