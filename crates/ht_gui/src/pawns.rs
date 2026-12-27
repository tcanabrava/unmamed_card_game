//! The pieces on the map: die-cut standees of the battle cast and pixel-art
//! place badges instead of `ht_map_view`'s plain pawns and signs, rings under
//! the stops in reach, and the target under the chosen stop.
//!
//! `ht_map_view` still places, scales and retains every piece; this swaps the
//! artwork inside. Anyone without a picture keeps the plain pawn.
use crate::prelude::*;
use bevy::light::NotShadowCaster;
use bevy::render::render_resource::AsBindGroup;
use bevy::shader::ShaderRef;
use ht_battle_view::ReducedMotion;
use std::collections::HashMap;

/// Canvas edge in piece units (about one screen pixel each).
const PLAYER_SIZE: f32 = 92.;
const ACTOR_SIZE: f32 = 80.;
/// The feet stand this high, on top of the base.
const BASE_TOP: f32 = 6.;
/// Moves a picture on screen, so its drawn feet cover the base: down past the
/// cream edge, and towards the camera so the base does not cut into it.
const FOOTING: Vec3 = Vec3::new(0., -13., 24.);
/// Rings leaving the student and the target, per second.
const RINGS: f32 = 0.7;
/// Who is met here stands to the right, facing the student.
const COMPANION: f32 = 64.;

/// Width and height of a badge; its tip touches the place.
const BADGE_SIZE: Vec2 = Vec2::new(47., 54.);
/// Badges in `assets/ui/places` (see `tools/make_badges.py`): one per kind of
/// place, then the special ones.
const BADGES: [&str; 14] = [
    "street",
    "hub",
    "friend",
    "bridge",
    "bar",
    "restaurant",
    "job",
    "university",
    "residence",
    "cheap_residence",
    "abandoned",
    "unknown",
    "home",
    "goal",
];

/// Hung on the badge of a place with a store.
const TAGS: [&str; 4] = ["store_buy", "store_remove", "hospital", "clothes"];
const TAG_SIZE: f32 = 33.;

/// The cast with a picture in `assets/ui/pawns` (see `tools/make_pawns.py`).
const CAST: [&str; 19] = [
    "aggressive_drunk",
    "bad_professor",
    "beggar",
    "campaigner",
    "christmas_vendor",
    "exam_proctor",
    "expensive_waiter",
    "fake_collector",
    "gare_dealer",
    "housing_office",
    "landlord",
    "petition_scammer",
    "pickpocket",
    "police",
    "politician",
    "sabotaging_colleague",
    "shift_manager",
    "student",
    "thesis_supervisor",
];

#[derive(Asset, AsBindGroup, TypePath, Debug, Clone)]
struct PulseMaterial {
    #[uniform(0)]
    color: LinearRgba,
    #[uniform(0)]
    style: Vec4,
}

impl Material for PulseMaterial {
    fn fragment_shader() -> ShaderRef {
        "embedded://ht_gui/ground_pulse.wesl".into()
    }
    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Blend
    }
    /// Sorts after the fog plane and the route, wherever the camera is.
    fn depth_bias(&self) -> f32 {
        12_000.
    }
    fn enable_prepass() -> bool {
        false
    }
    fn enable_shadows() -> bool {
        false
    }
}

/// A cut-out picture in its own colours, day and night. It writes depth, so
/// fog and routes never paint over the pieces.
#[derive(Asset, AsBindGroup, TypePath, Debug, Clone)]
struct StandeeMaterial {
    #[texture(0)]
    #[sampler(1)]
    picture: Handle<Image>,
    /// x: how far the colours sink back, for stops out of reach.
    #[uniform(2)]
    shade: Vec4,
}

impl Material for StandeeMaterial {
    fn fragment_shader() -> ShaderRef {
        "embedded://ht_gui/standee.wesl".into()
    }
    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Mask(0.5)
    }
    fn enable_prepass() -> bool {
        false
    }
    fn enable_shadows() -> bool {
        false
    }
    fn specialize(
        _: &bevy::pbr::MaterialPipeline,
        descriptor: &mut bevy::render::render_resource::RenderPipelineDescriptor,
        _: &bevy::mesh::MeshVertexBufferLayoutRef,
        _: bevy::pbr::MaterialPipelineKey<Self>,
    ) -> Result<(), bevy::render::render_resource::SpecializedMeshPipelineError> {
        // Walking left mirrors the picture.
        descriptor.primitive.cull_mode = None;
        // Drawn with the cut-outs, right after the solid ground, so the soft
        // edge can blend and the picture still writes depth.
        if let Some(target) =
            descriptor.fragment.as_mut().and_then(|f| f.targets.first_mut()?.as_mut())
        {
            target.blend = Some(bevy::render::render_resource::BlendState::ALPHA_BLENDING);
        }
        Ok(())
    }
}

pub(crate) struct PawnPlugin;
impl Plugin for PawnPlugin {
    fn build(&self, app: &mut App) {
        bevy::asset::embedded_asset!(app, "ground_pulse.wesl");
        bevy::asset::embedded_asset!(app, "standee.wesl");
        app.add_plugins(crate::mipmaps::MipmapPlugin)
            .add_plugins(MaterialPlugin::<PulseMaterial>::default())
            .add_plugins(MaterialPlugin::<StandeeMaterial>::default())
            .add_systems(Startup, load)
            .add_systems(
                Update,
                (dress, dress_student)
                    .after(ht_map_view::MapViewSystems::Scene)
                    .in_set(UiStage::Map),
            )
            .add_systems(
                PostUpdate,
                animate
                    .after(bevy::camera::CameraUpdateSystems)
                    .before(bevy::transform::TransformSystems::Propagate),
            );
    }
}

#[derive(Resource)]
struct PawnArt {
    pictures: HashMap<&'static str, Handle<StandeeMaterial>>,
    out_of_reach: HashMap<&'static str, Handle<StandeeMaterial>>,
    /// The soft shadow under a badge.
    shadow: Handle<PulseMaterial>,
    arrow: Handle<StandeeMaterial>,
    ink: Handle<StandardMaterial>,
    /// A picture standing on its bottom edge.
    standee: Handle<Mesh>,
    ground: Handle<Mesh>,
    disc: Handle<Mesh>,
}

/// Turns to the camera and plays its idle or walking steps.
#[derive(Component)]
struct Standee {
    at: Vec3,
    size: Vec2,
    footing: Vec3,
    /// Characters breathe; badges hold still.
    alive: bool,
    travels: bool,
    phase: f32,
}
/// Turns to the camera and hops above this point over the chosen stop.
#[derive(Component)]
struct Arrow(Vec3);
#[derive(Clone, Copy, PartialEq)]
enum Reach {
    /// No movement to spend now.
    Neutral,
    Yes,
    /// In reach, and what the first trip is for.
    Wanted,
    No,
}
/// What the piece was last dressed as; `None` keeps the plain piece.
#[derive(Component, PartialEq)]
struct Dressed(Option<&'static str>, Reach, Option<&'static str>);

fn load(
    mut commands: Commands,
    assets: Res<AssetServer>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut standees: ResMut<Assets<StandeeMaterial>>,
    mut pulses: ResMut<Assets<PulseMaterial>>,
) {
    let mut picture = |name: &str, shade: f32| {
        standees.add(StandeeMaterial {
            picture: assets.load(format!("ui/{name}.png")),
            shade: Vec4::splat(shade),
        })
    };
    let mut pictures: HashMap<_, _> =
        CAST.map(|name| (name, picture(&format!("pawns/{name}"), 0.))).into();
    pictures.extend(BADGES.map(|name| (name, picture(&format!("places/{name}"), 0.))));
    pictures.extend(TAGS.map(|name| (name, picture(&format!("places/{name}"), 0.))));
    let out_of_reach = BADGES
        .iter()
        .chain(&TAGS)
        .map(|name| (*name, picture(&format!("places/{name}"), 1.)))
        .collect();
    let arrow = picture("pawns/arrow", 0.);
    commands.insert_resource(PawnArt {
        pictures,
        out_of_reach,
        shadow: pulses.add(PulseMaterial {
            color: LinearRgba::WHITE,
            style: Vec4::ZERO,
        }),
        arrow,
        ink: materials.add(base(Color::srgb(0.05, 0.04, 0.12))),
        standee: meshes.add(
            Rectangle::new(1., 1.)
                .mesh()
                .build()
                .translated_by(Vec3::Y * 0.5),
        ),
        ground: meshes.add(Rectangle::new(1., 1.)),
        disc: meshes.add(
            Cylinder::new(1., 1.)
                .mesh()
                .build()
                .rotated_by(Quat::from_rotation_x(std::f32::consts::FRAC_PI_2)),
        ),
    });
}

/// Puts the chosen look on the student's piece.
fn dress_student(
    pawns: Option<Res<PawnArt>>,
    student: Option<Res<StudentArt>>,
    mut materials: ResMut<Assets<StandeeMaterial>>,
) {
    let (Some(pawns), Some(student)) = (pawns, student) else { return };
    let Some(piece) = &student.piece else { return };
    let id = &pawns.pictures["student"];
    if materials.get(id).is_some_and(|m| m.picture != *piece)
        && let Some(mut material) = materials.get_mut(id)
    {
        material.picture = piece.clone();
    }
}

fn base(color: Color) -> StandardMaterial {
    let glow = color.to_linear() * 0.35;
    StandardMaterial {
        base_color: color,
        perceptual_roughness: 0.4,
        emissive: glow,
        ..default()
    }
}

/// Everyone standing at `id`: the piece itself, then who is met there.
/// `rebuild_map` only describes threats and officials the student can see.
fn cast_at(state: &UiState, place: &ScenePlace) -> [Option<&'static str>; 2] {
    let known = |id: &str| CAST.iter().copied().find(|name| *name == id);
    let game = &state.game;
    let enemy = || {
        game.node_enemies
            .get(&place.id)
            .or(match &game.phase {
                Phase::Encounter(encounter) if place.travels => Some(&encounter.enemy),
                _ => None,
            })
            .or_else(|| {
                let boss = game.waiting_boss()?;
                (game.map().exit == place.id).then_some(&boss.enemy)
            })
            .and_then(|id| known(id))
    };
    let who = |piece| match piece {
        MarkerPiece::Player => known("student"),
        MarkerPiece::SpikedPawn => enemy(),
        MarkerPiece::DiamondPawn => known("police"),
        MarkerPiece::HattedPawn => known("politician"),
        _ => None,
    };
    [who(place.piece), place.companion.and_then(|(piece, _)| who(piece))]
}

/// The badge for a place without anyone on it. The sign `rebuild_map` chose
/// says whether the place is known, so this never discloses more.
fn badge_at(state: &UiState, place: &ScenePlace) -> Option<&'static str> {
    let name = match place.piece {
        MarkerPiece::Sign("?") => "unknown",
        MarkerPiece::Sign(_) => state.game.map().node(&place.id)?.kind.as_str(),
        MarkerPiece::House => "home",
        MarkerPiece::Flag => "goal",
        _ => return None,
    };
    BADGES.iter().copied().find(|badge| *badge == name)
}

/// The tag for a store, a hospital or a clothes shop. Unexplored places keep theirs secret.
fn tag_at(game: &Game, exploration: &Exploration, place: &ScenePlace) -> Option<&'static str> {
    use ht_core::data::StoreKind;
    let known = !place.travels && exploration.known(place.position.truncate());
    if !known {
        return None;
    }
    match game.store_at(&place.id) {
        Some(StoreKind::Bookshop) => Some(TAGS[0]),
        Some(StoreKind::Recycling) => Some(TAGS[1]),
        None if game.hospital_price(&place.id).is_some() => Some(TAGS[2]),
        None => (!game.garments_at(&place.id).is_empty()).then_some(TAGS[3]),
    }
}

/// The badge of a kind of place.
pub(crate) fn badge(kind: &str) -> Option<&'static str> {
    BADGES.iter().copied().find(|name| *name == kind)
}

/// The picture of a character, if one was made.
pub(crate) fn figure(id: &str) -> Option<&'static str> {
    CAST.iter().copied().find(|name| *name == id)
}

/// The place under the cursor. The map crate only knows its own shorter
/// pieces, so the upper body of a standee is checked here.
pub(crate) fn pick_place<'a>(
    scene: &'a MapScene,
    state: &UiState,
    p: Vec2,
    zoom: f32,
    camera: &Camera,
    tf: &GlobalTransform,
) -> Option<&'a str> {
    scene.pick(p, zoom, camera, tf).or_else(|| {
        scene
            .places
            .iter()
            .filter(|place| place.role.marker_visible(zoom) && (cast_at(state, place)[0].or(badge_at(state, place))).is_some())
            .filter_map(|place| {
                let feet = camera.world_to_viewport(tf, place.position).ok()?;
                let size = marker_size(place.role)
                    * if place.travels {
                        PLAYER_SIZE
                    } else if cast_at(state, place)[0].is_some() {
                        ACTOR_SIZE
                    } else {
                        BADGE_SIZE.y
                    };
                let body = Rect::from_corners(
                    feet - Vec2::new(size * 0.35, size + FOOTING.y),
                    feet + Vec2::new(size * 0.35, 0.),
                );
                body.contains(p)
                    .then_some((body.center().distance(p), place.id.as_str()))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, id)| id)
    })
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn dress(
    mut commands: Commands,
    state: Res<UiState>,
    (scene, exploration): (Res<MapScene>, Res<Exploration>),
    cache: Res<MapEntityCache>,
    art: Option<Res<PawnArt>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut pulses: ResMut<Assets<PulseMaterial>>,
    groups: Query<&Children>,
    markers: Query<(Entity, Option<&Dressed>), With<MapMarker>>,
    fresh: Query<(), Added<MapMarker>>,
    reduced: Option<Res<ReducedMotion>>,
    rolling: Option<Res<Presentation>>,
    mut drawn: Local<(u64, bool)>,
) {
    let Some(art) = art else { return };
    let rolling = rolling.is_some_and(|roll| roll.busy());
    let rings = if reduced.as_ref().is_some_and(|r| r.0) { 0. } else { RINGS };
    if reduced.is_some_and(|r| r.is_changed()) {
        for (_, pulse) in pulses.iter_mut() {
            pulse.style.x = rings;
        }
    }
    if *drawn == (scene.revision, rolling) && fresh.is_empty() {
        return;
    }
    *drawn = (scene.revision, rolling);
    // The rings would give the result away while the die still tumbles.
    let moving = !rolling && matches!(state.game.phase, Phase::Move { .. });
    let reachable: BTreeSet<_> = state.game.destinations().into_iter().map(|(id, _)| id).collect();
    // On the first trip only the rooms stand out; the rest is still open.
    let wanted = if rolling { default() } else { wanted_stops(&state) };
    for place in &scene.places {
        let Some(group) = cache
            .nodes
            .get(&place.id)
            .and_then(|(_, group)| groups.get(*group).ok())
        else {
            continue;
        };
        let cast = cast_at(&state, place);
        let badge = badge_at(&state, place);
        let reach = match moving && !place.travels {
            false => Reach::Neutral,
            true if wanted.contains(&place.id) => Reach::Wanted,
            true if reachable.contains(&place.id) && wanted.is_empty() => Reach::Yes,
            true => Reach::No,
        };
        // The map spawns a place's own piece first, then its companion.
        let pieces = group.iter().filter_map(|child| markers.get(child).ok());
        for (index, (entity, dressed)) in pieces.take(2).enumerate() {
            let who = cast[index].or(badge.filter(|_| index == 0));
            let tag = tag_at(&state.game, &exploration, place).filter(|_| index == 0);
            let look = Dressed(who, reach, tag);
            if dressed.is_some_and(|d| *d == look || who.is_none()) {
                continue;
            }
            let selected = index == 0 && place.role == MapRole::Selected;
            let player = index == 0 && place.travels;
            commands.entity(entity).insert(look);
            if who.is_some() {
                commands.entity(entity).despawn_children();
            }
            commands.entity(entity).with_children(|marker| {
                let offset = Vec3::X * if index == 1 { COMPANION } else { 0. };
                let in_reach = index == 0 && matches!(reach, Reach::Yes | Reach::Wanted);
                let character = cast[index].is_some();
                if player || selected || in_reach {
                    marker.spawn((
                        Mesh3d(art.ground.clone()),
                        MeshMaterial3d(pulses.add(PulseMaterial {
                            color: if selected || reach == Reach::Wanted && !player {
                                GOLD
                            } else if player {
                                PLAYER_COLOR
                            } else {
                                CARD_FACE
                            }
                            .to_linear(),
                            style: Vec4::new(rings, f32::from(selected), 1., f32::from(in_reach && !selected)),
                        })),
                        Transform::from_scale(Vec3::splat(if player || selected { 104. } else { 84. })),
                        Pickable::IGNORE,
                        NotShadowCaster,
                    ));
                }
                let size = if !character {
                    BADGE_SIZE
                } else if player {
                    Vec2::splat(PLAYER_SIZE)
                } else {
                    Vec2::splat(ACTOR_SIZE)
                };
                let (rest, footing) = if character {
                    (offset + Vec3::Z * BASE_TOP, FOOTING)
                } else {
                    (Vec3::Z * 2., Vec3::new(0., -5., 12.))
                };
                if who.is_some() && !character && !selected && !in_reach {
                    marker.spawn((
                        Mesh3d(art.ground.clone()),
                        MeshMaterial3d(art.shadow.clone()),
                        Transform::from_scale(Vec3::splat(40.)),
                        Pickable::IGNORE,
                        NotShadowCaster,
                    ));
                }
                if character {
                    let color = place
                        .companion
                        .filter(|_| index == 1)
                        .map_or(place.fill, |(_, color)| color);
                    let rim = if selected { GOLD } else { color };
                    let rim = materials.add(base(rim));
                    for (z, radius, height, material) in [
                        (1.5, 26., 3., art.ink.clone()),
                        (3.5, 23.5, 3., rim),
                        (5., 17., 1., art.ink.clone()),
                    ] {
                        marker.spawn((
                            Mesh3d(art.disc.clone()),
                            MeshMaterial3d(material),
                            Transform::from_translation(offset + Vec3::Z * z)
                                .with_scale(Vec3::new(radius, radius, height)),
                            Pickable::IGNORE,
                            NotShadowCaster,
                        ));
                    }
                }
                if let Some(who) = who {
                    let shelf = if reach == Reach::No && !character && !selected {
                        &art.out_of_reach
                    } else {
                        &art.pictures
                    };
                    marker.spawn((
                        Standee {
                            at: rest,
                            size,
                            footing,
                            alive: character,
                            travels: player,
                            phase: (entity.index_u32() % 7) as f32 * 0.13,
                        },
                        Mesh3d(art.standee.clone()),
                        MeshMaterial3d(shelf[who].clone()),
                        Transform::from_translation(rest).with_scale(size.extend(1.)),
                        Pickable::IGNORE,
                        NotShadowCaster,
                    ));
                }
                if let Some(tag) = tag.filter(|_| who.is_some()) {
                    let shelf = if reach == Reach::No && !selected {
                        &art.out_of_reach
                    } else {
                        &art.pictures
                    };
                    // On the upper right of the badge, and in front of it.
                    let hang = Vec3::new(size.x * 0.46, size.y * 0.52, 2.);
                    marker.spawn((
                        Standee {
                            at: rest,
                            size: Vec2::splat(TAG_SIZE),
                            footing: footing + hang,
                            alive: false,
                            travels: false,
                            phase: 0.,
                        },
                        Mesh3d(art.standee.clone()),
                        MeshMaterial3d(shelf[tag].clone()),
                        Transform::from_translation(rest).with_scale(Vec3::splat(TAG_SIZE)),
                        Pickable::IGNORE,
                        NotShadowCaster,
                    ));
                }
                if selected {
                    // Above a standee's head, or above the sign on its post.
                    let (z, above) = if who.is_some() {
                        (rest.z, size.y + footing.y + if character { 0. } else { 6. })
                    } else {
                        (50., 6.)
                    };
                    marker
                        .spawn((
                            Arrow(Vec3::Z * z),
                            Transform::from_translation(Vec3::Z * z),
                            Visibility::Inherited,
                        ))
                        .with_child((
                            Mesh3d(art.standee.clone()),
                            MeshMaterial3d(art.arrow.clone()),
                            Transform::from_translation(Vec3::Y * above)
                                .with_scale(Vec3::new(30., 28., 1.)),
                            Pickable::IGNORE,
                            NotShadowCaster,
                        ));
                }
            });
        }
    }
}

/// Two-frame idle breathing and a waddle while walking, stepped like the
/// battle poses rather than eased. The map moves and scales the pieces.
#[allow(clippy::type_complexity)]
fn animate(
    time: Res<Time>,
    motion: Res<TravelMotion>,
    reduced: Option<Res<ReducedMotion>>,
    camera: Single<&Transform, (With<CityCamera>, Without<Standee>, Without<Arrow>)>,
    mut standees: Query<(&Standee, &mut Transform), Without<Arrow>>,
    mut arrows: Query<(&Arrow, &mut Transform)>,
    mut walk: Local<(Option<Vec3>, f32)>,
) {
    let still = reduced.is_some_and(|r| r.0);
    let now = time.elapsed_secs();
    if let Some(at) = motion.position {
        let dx = walk.0.map_or(0., |before| at.x - before.x);
        // Small sideways steps on a north-south street do not turn him round.
        if !motion.busy() {
            walk.1 = 1.;
        } else if dx.abs() > 0.4 {
            walk.1 = dx.signum();
        }
        walk.0 = Some(at);
    }
    for (standee, mut transform) in &mut standees {
        let walking = standee.travels && motion.busy();
        let (lean, squash) = if still || !standee.alive {
            (0., 1.)
        } else if walking {
            (if (now * 7.).fract() < 0.5 { 0.13 } else { -0.13 }, 1.)
        } else {
            (0., if (now * 0.9 + standee.phase).fract() < 0.5 { 1. } else { 0.965 })
        };
        let facing = if standee.travels && walk.1 < 0. { -1. } else { 1. };
        let next = Transform {
            translation: standee.at + camera.rotation * standee.footing,
            rotation: camera.rotation * Quat::from_rotation_z(lean),
            scale: Vec3::new(standee.size.x * facing, standee.size.y * squash, 1.),
        };
        transform.set_if_neq(next);
    }
    let hop = if still { 0. } else { ((now * 5.).sin().abs() * 4.).round() * 2.5 };
    for (arrow, mut transform) in &mut arrows {
        transform.set_if_neq(Transform {
            translation: arrow.0 + camera.rotation * Vec3::Y * hop,
            rotation: camera.rotation,
            scale: Vec3::ONE,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_enemy_and_kind_of_place_has_a_piece() {
        let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets");
        let data = GameData::load(format!("{root}/data")).unwrap();
        for id in data.enemies.keys() {
            assert!(CAST.contains(&id.as_str()), "{id} has no map piece");
        }
        for kind in data.node_types.keys() {
            assert!(BADGES.contains(&kind.as_str()), "{kind} has no badge");
        }
        let pawns = CAST.iter().chain(&["arrow"]).map(|name| format!("pawns/{name}"));
        for name in pawns.chain(BADGES.iter().chain(&TAGS).map(|name| format!("places/{name}"))) {
            let path = format!("{root}/ui/{name}.png");
            assert!(std::path::Path::new(&path).is_file(), "{path} is missing");
        }
    }
}
