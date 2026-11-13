//! Raised board-game pawns and stop-sign totems. Dimensions are in screen pixels.
use crate::prelude::*;
use std::collections::BTreeMap;
#[derive(Resource)]
pub(crate) struct MarkerAssets {
    cylinder: Handle<Mesh>,
    sphere: Handle<Mesh>,
    cone: Handle<Mesh>,
    cube: Handle<Mesh>,
    diamond: Handle<Mesh>,
    ring: Handle<Mesh>,
    roof: Handle<Mesh>,
    icons: BTreeMap<&'static str, Handle<StandardMaterial>>,
    colors: BTreeMap<[u32; 4], Handle<StandardMaterial>>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum MarkerPiece {
    Player,
    Enemy,
    Police,
    Official,
    Goal,
    Home,
    Sign(&'static str),
}
pub(crate) fn place_symbol(kind: &str, known: bool) -> &'static str {
    if !known {
        return "?";
    }
    match kind {
        "residence" | "cheap_residence" | "friend" | "abandoned" => "⌂",
        "university" => "U",
        "job" => "€",
        "restaurant" => "F",
        "bar" => "B",
        "hub" => "T",
        _ => "•",
    }
}
pub(crate) fn marker_size(role: MapRole) -> f32 {
    match role {
        MapRole::Player => 1.12,
        MapRole::Selected | MapRole::Threat => 1.,
        MapRole::Goal | MapRole::Home => 0.95,
        MapRole::Street | MapRole::Notice => 0.65,
        _ => 0.82,
    }
}
pub(crate) fn setup_markers(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
) {
    let icons = crate::marker_icons::SYMBOLS
        .into_iter()
        .map(|s| {
            let image = images.add(crate::marker_icons::icon(s));
            (
                s,
                materials.add(StandardMaterial {
                    base_color_texture: Some(image),
                    perceptual_roughness: 0.5,
                    emissive: LinearRgba::rgb(0.12, 0.12, 0.12),
                    ..default()
                }),
            )
        })
        .collect();
    commands.insert_resource(MarkerAssets {
        cylinder: meshes.add(Cylinder::new(1., 1.)),
        sphere: meshes.add(Sphere::new(1.).mesh().uv(20, 12)),
        cone: meshes.add(Cone::new(1., 1.)),
        cube: meshes.add(Cuboid::new(1., 1., 1.)),
        diamond: meshes.add(ht_dice_view::mesh::generate(8).mesh),
        ring: meshes.add(Torus::new(0.88, 1.)),
        roof: meshes.add(crate::marker_mesh::house_roof()),
        icons,
        colors: BTreeMap::new(),
    });
}
impl MarkerAssets {
    fn color(
        &mut self,
        materials: &mut Assets<StandardMaterial>,
        color: Color,
    ) -> Handle<StandardMaterial> {
        let c = color.to_linear();
        let key = [
            c.red.to_bits(),
            c.green.to_bits(),
            c.blue.to_bits(),
            c.alpha.to_bits(),
        ];
        self.colors
            .entry(key)
            .or_insert_with(|| {
                materials.add(StandardMaterial {
                    base_color: color,
                    perceptual_roughness: 0.36,
                    metallic: 0.08,
                    emissive: LinearRgba::rgb(c.red * 0.12, c.green * 0.12, c.blue * 0.12),
                    ..default()
                })
            })
            .clone()
    }
    pub fn spawn(
        &mut self,
        parent: &mut ChildSpawnerCommands,
        materials: &mut Assets<StandardMaterial>,
        piece: MarkerPiece,
        fill: Color,
        accent: Color,
        offset: Vec3,
    ) {
        let body = self.color(materials, fill);
        let base = self.color(materials, accent);
        let dark = self.color(materials, Color::srgb(0.025, 0.045, 0.06));
        let stand = Quat::from_rotation_x(std::f32::consts::FRAC_PI_2);
        parent
            .spawn((
                Transform::from_translation(offset),
                Visibility::Inherited,
                Pickable::IGNORE,
            ))
            .with_children(|p| {
                let part = |p: &mut ChildSpawnerCommands,
                            mesh: Handle<Mesh>,
                            material: Handle<StandardMaterial>,
                            position: Vec3,
                            size: Vec3,
                            rotation: Quat| {
                    p.spawn((
                        Mesh3d(mesh),
                        MeshMaterial3d(material),
                        Transform::from_translation(position)
                            .with_scale(size)
                            .with_rotation(rotation),
                        Pickable::IGNORE,
                    ));
                };
                part(
                    p,
                    self.cylinder.clone(),
                    dark.clone(),
                    Vec3::Z * 1.5,
                    Vec3::new(16., 3., 16.),
                    stand,
                );
                part(
                    p,
                    self.cylinder.clone(),
                    base.clone(),
                    Vec3::Z * 3.5,
                    Vec3::new(14., 3., 14.),
                    stand,
                );
                match piece {
                    MarkerPiece::Player
                    | MarkerPiece::Enemy
                    | MarkerPiece::Police
                    | MarkerPiece::Official => {
                        part(
                            p,
                            self.cone.clone(),
                            body.clone(),
                            Vec3::Z * 17.,
                            Vec3::new(10., 23., 10.),
                            stand,
                        );
                        part(
                            p,
                            self.cylinder.clone(),
                            body.clone(),
                            Vec3::Z * 27.,
                            Vec3::new(7., 4., 7.),
                            stand,
                        );
                        if piece == MarkerPiece::Enemy {
                            part(
                                p,
                                self.cone.clone(),
                                body,
                                Vec3::Z * 35.,
                                Vec3::new(9., 15., 9.),
                                stand,
                            );
                        } else {
                            part(
                                p,
                                if piece == MarkerPiece::Police {
                                    self.diamond.clone()
                                } else {
                                    self.sphere.clone()
                                },
                                body,
                                Vec3::Z * 36.,
                                Vec3::splat(8.),
                                Quat::IDENTITY,
                            );
                        }
                        if piece == MarkerPiece::Official {
                            part(
                                p,
                                self.cylinder.clone(),
                                dark.clone(),
                                Vec3::Z * 43.,
                                Vec3::new(11., 2., 11.),
                                stand,
                            );
                            part(
                                p,
                                self.cylinder.clone(),
                                dark,
                                Vec3::Z * 47.,
                                Vec3::new(7., 7., 7.),
                                stand,
                            );
                        }
                    }
                    MarkerPiece::Home => {
                        part(
                            p,
                            self.cube.clone(),
                            body.clone(),
                            Vec3::Z * 15.,
                            Vec3::new(21., 20., 20.),
                            Quat::IDENTITY,
                        );
                        part(
                            p,
                            self.roof.clone(),
                            body,
                            Vec3::Z * 25.,
                            Vec3::ONE,
                            Quat::IDENTITY,
                        );
                        part(
                            p,
                            self.cube.clone(),
                            self.icons["⌂"].clone(),
                            Vec3::new(0., -10.1, 15.),
                            Vec3::new(13., 13., 0.6),
                            stand,
                        );
                    }
                    MarkerPiece::Goal => {
                        part(
                            p,
                            self.cylinder.clone(),
                            dark,
                            Vec3::Z * 23.,
                            Vec3::new(2.5, 38., 2.5),
                            stand,
                        );
                        part(
                            p,
                            self.cube.clone(),
                            base,
                            Vec3::new(9., 0., 34.),
                            Vec3::new(22., 4., 17.),
                            Quat::IDENTITY,
                        );
                        part(
                            p,
                            self.sphere.clone(),
                            body,
                            Vec3::Z * 43.,
                            Vec3::splat(3.5),
                            Quat::IDENTITY,
                        );
                    }
                    MarkerPiece::Sign(symbol) => {
                        part(
                            p,
                            self.cylinder.clone(),
                            body,
                            Vec3::Z * 15.,
                            Vec3::new(2.8, 23., 2.8),
                            stand,
                        );
                        part(
                            p,
                            self.cube.clone(),
                            self.icons[symbol].clone(),
                            Vec3::Z * 32.,
                            Vec3::splat(32.),
                            stand,
                        );
                    }
                }
                if piece == MarkerPiece::Player {
                    p.spawn((
                        PlayerPulse,
                        Mesh3d(self.ring.clone()),
                        MeshMaterial3d(self.color(materials, PLAYER_COLOR)),
                        Transform::from_translation(Vec3::Z * 2.)
                            .with_rotation(stand)
                            .with_scale(Vec3::splat(24.)),
                        Pickable::IGNORE,
                    ));
                }
            });
    }
}
/// The same projected 3D volume is used for hover and clicks, including the post.
pub(crate) fn marker_hit_rect(
    camera: &Camera,
    tf: &GlobalTransform,
    anchor: Vec3,
    role: MapRole,
    extra: bool,
) -> Option<Rect> {
    let point = camera.world_to_viewport(tf, anchor).ok()?;
    let unit = camera.world_to_viewport(tf, anchor + Vec3::X).ok()?;
    let scale = marker_size(role) / point.distance(unit).max(0.001);
    let mut lo = Vec2::splat(f32::INFINITY);
    let mut hi = Vec2::splat(f32::NEG_INFINITY);
    let radius = if role == MapRole::Player { 28. } else { 18. };
    for x in [if extra { -64. } else { -radius }, radius] {
        for y in [-radius, radius] {
            for z in [0., 52.] {
                let p = camera
                    .world_to_viewport(tf, anchor + Vec3::new(x, y, z) * scale)
                    .ok()?;
                lo = lo.min(p);
                hi = hi.max(p);
            }
        }
    }
    let centre = (lo + hi) * 0.5;
    let half = ((hi - lo) * 0.5 + Vec2::splat(5.)).max(Vec2::splat(22.));
    Some(Rect::from_corners(centre - half, centre + half))
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::camera::CameraProjection;
    #[test]
    fn unknown_signs_never_disclose_purpose() {
        for kind in [
            "residence",
            "job",
            "university",
            "hub",
            "bar",
            "restaurant",
            "street",
        ] {
            assert_eq!(place_symbol(kind, false), "?");
        }
        assert_ne!(place_symbol("hub", true), place_symbol("residence", true));
    }
    #[test]
    fn raised_caps_and_companion_threats_remain_clickable_at_every_zoom_and_tilt() {
        for zoom in [MIN_ZOOM, 1., MAX_ZOOM] {
            for tilt in [0.0_f32, 0.45, 0.85] {
                let mut camera = Camera::default();
                camera.computed.target_info = Some(bevy::camera::RenderTargetInfo {
                    physical_size: UVec2::new(1600, 960),
                    scale_factor: 1.,
                });
                camera.computed.clip_from_view = PerspectiveProjection {
                    fov: 60.0_f32.to_radians(),
                    aspect_ratio: 1600. / 960.,
                    ..default()
                }
                .get_clip_from_view();
                let distance = 960. * zoom / (2. * 30.0_f32.to_radians().tan());
                let anchor = Vec3::new(0., 0., 80.);
                let transform = GlobalTransform::from(
                    Transform::from_translation(
                        anchor + Vec3::new(0., -tilt.sin(), tilt.cos()) * distance,
                    )
                    .looking_at(anchor, Vec3::Y),
                );
                for role in [
                    MapRole::Player,
                    MapRole::Selected,
                    MapRole::Place,
                    MapRole::Landmark,
                ] {
                    let rect = marker_hit_rect(&camera, &transform, anchor, role, true).unwrap();
                    assert!(rect.width() >= 44. && rect.height() >= 44.);
                    let point = camera.world_to_viewport(&transform, anchor).unwrap();
                    let unit = camera
                        .world_to_viewport(&transform, anchor + Vec3::X)
                        .unwrap();
                    let scale = marker_size(role) / point.distance(unit);
                    for local in [Vec3::ZERO, Vec3::Z * 44., Vec3::new(-45., 0., 42.)] {
                        let screen = camera
                            .world_to_viewport(&transform, anchor + local * scale)
                            .unwrap();
                        assert!(
                            rect.contains(screen),
                            "{zoom}/{tilt}/{role:?}: {screen:?} outside {rect:?}"
                        );
                    }
                }
            }
        }
    }
}

/// Size before hierarchy propagation so newly spawned meshes never render at unit scale.
pub(crate) fn size_markers(
    camera: Single<(&Camera, &Transform), With<CityCamera>>,
    cam: Res<CameraControl>,
    mut markers: Query<(&MapMarker, &mut Transform, &mut Visibility), Without<CityCamera>>,
) {
    let global = GlobalTransform::from(*camera.1);
    for (marker, mut tf, mut visibility) in &mut markers {
        if marker.role.marker_visible(cam.zoom)
            && let (Ok(point), Ok(unit)) = (
                camera.0.world_to_viewport(&global, tf.translation),
                camera
                    .0
                    .world_to_viewport(&global, tf.translation + Vec3::X),
            )
        {
            tf.scale = Vec3::splat(marker_size(marker.role) / point.distance(unit).max(0.001));
            *visibility = Visibility::Inherited;
        } else {
            *visibility = Visibility::Hidden;
        }
    }
}
#[derive(Resource, Default)]
pub(crate) struct MapEntityCache {
    pub key: Option<(usize, u64, usize)>,
    pub root: Option<Entity>,
    pub nodes: BTreeMap<String, (String, Entity)>,
}
