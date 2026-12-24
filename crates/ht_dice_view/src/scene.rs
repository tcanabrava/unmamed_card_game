//! A separate lit 3D scene, rendered live into an image the host can show
//! anywhere (a dialog, a HUD corner), plus the clock of one roll.
use crate::mesh::{self as dice_mesh, DieFace};
use bevy::prelude::*;
use bevy::{
    camera::{Exposure, RenderTarget, visibility::RenderLayers},
    render::render_resource::TextureFormat,
};
use std::collections::BTreeMap;

#[derive(Component)]
pub struct DiceCamera;
#[derive(Component)]
pub struct DiceBody;
#[derive(Component)]
pub struct DieResult;
struct Model {
    mesh: Handle<Mesh>,
    material: Handle<StandardMaterial>,
    faces: Vec<DieFace>,
    points: Vec<Vec3>,
    rims: BTreeMap<u32, Handle<Mesh>>,
}
/// Seconds of tumbling before the result is shown.
pub const REVEAL: f32 = 0.9;
/// Seconds until the roll is over and the scene stops rendering.
pub const DONE: f32 = 2.2;

/// Where the dice scene renders, so it never shows up in the host's cameras.
#[derive(Resource, Clone, Copy)]
pub struct DiceViewConfig {
    pub render_layer: usize,
}

/// The clock of the roll being shown. The host starts it with a result it
/// already knows; the animation only reveals that result.
#[derive(Resource, Default)]
pub struct DiceRoller {
    roll: Option<(u32, u32)>,
    elapsed: f32,
    speed: f32,
    preview: Option<(u32, u32)>,
}
impl DiceRoller {
    /// Shows a die with `sides` faces (4, 6, 8, 12 or 20) landing on `value`.
    pub fn start(&mut self, sides: u32, value: u32) {
        self.start_at_speed(sides, value, 1.);
    }

    /// Apply the host's animation speed to this roll only.
    pub fn start_at_speed(&mut self, sides: u32, value: u32, speed: f32) {
        assert!(speed.is_finite() && speed > 0.);
        self.speed = speed;
        assert!([4, 6, 8, 12, 20].contains(&sides), "no d{sides} model");
        assert!(
            (1..=sides).contains(&value),
            "a d{sides} cannot show {value}"
        );
        self.preview = None;
        self.roll = Some((sides, value));
        self.elapsed = 0.;
    }

    /// Immediately settle the active roll, keeping the result on screen.
    pub fn reveal(&mut self) {
        if self.roll.is_some() {
            self.elapsed = self.elapsed.max(REVEAL);
        }
    }

    pub fn show_preview(&mut self, sides: u32, value: u32) {
        assert!([4, 6, 8, 12, 20].contains(&sides));
        self.roll = None;
        assert!((1..=sides).contains(&value));
        self.preview = Some((sides, value));
    }
    pub fn stop(&mut self) {
        self.roll = None;
        self.preview = None;
    }

    /// Jumps to the result, or past it if it is already shown.
    pub fn skip(&mut self) {
        if self.elapsed > 0.15 {
            self.elapsed = if self.elapsed < REVEAL { REVEAL } else { DONE };
        }
    }

    pub fn busy(&self) -> bool {
        self.roll.is_some()
    }

    /// The die has landed and shows its result.
    pub fn revealed(&self) -> bool {
        self.roll.is_some() && self.elapsed >= REVEAL
    }
}

#[derive(Resource)]
pub struct DiceScene {
    /// The live render of the dice scene: put it in an `ImageNode` or a sprite.
    pub image: Handle<Image>,
    models: BTreeMap<u32, Model>,
    current: u32,
    camera_rotation: Quat,
}
pub fn setup_dice_scene(
    mut commands: Commands,
    config: Option<Res<DiceViewConfig>>,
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
    for sides in [4, 6, 8, 12, 20] {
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
    let layer = RenderLayers::layer(config.map_or(1, |c| c.render_layer));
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
        *result.1 = if t >= REVEAL {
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
        let p = (t / REVEAL).clamp(0., 1.);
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

/// Advances the current roll and poses the die; idle when nothing is rolling.
pub fn animate_dice_scene(
    time: Res<Time>,
    mut roller: ResMut<DiceRoller>,
    mut scene: ResMut<DiceScene>,
    mut body: Single<
        (
            &mut Mesh3d,
            &mut MeshMaterial3d<StandardMaterial>,
            &mut Transform,
        ),
        With<DiceBody>,
    >,
    mut camera: Single<&mut Camera, With<DiceCamera>>,
    mut result: Single<(&mut Mesh3d, &mut Visibility), (With<DieResult>, Without<DiceBody>)>,
) {
    let Some((sides, value)) = roller.roll.or(roller.preview) else {
        if camera.is_active {
            camera.is_active = false;
        }
        return;
    };
    if roller.roll.is_some() {
        roller.elapsed += time.delta_secs() * roller.speed;
    } else {
        roller.elapsed = REVEAL;
    }
    camera.is_active = true;
    let (mesh, material, transform) = &mut *body;
    let (rim, visibility) = &mut *result;
    scene.pose(
        sides,
        value,
        roller.elapsed,
        (rim, visibility),
        (mesh, material, transform),
    );
    if roller.roll.is_some() && roller.elapsed >= DONE {
        roller.roll = None;
        camera.is_active = false;
    }
}
