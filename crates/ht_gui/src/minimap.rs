//! The overview image: zoomed to the ground the player has charted, so the
//! first turns do not show a black square with one lit corner.
use crate::prelude::*;
use bevy::ui::RelativeCursorPosition;

#[derive(Component)]
pub(crate) struct Minimap;

/// Never zoom in further than this many sight circles across.
const MIN_SPAN: f32 = SIGHT * 2.7;
/// Unexplored ground: paper that has not been drawn on yet.
const UNCHARTED: [u8; 4] = [33, 47, 66, 255];
const UNCHARTED_HATCH: [u8; 4] = [46, 63, 85, 255];
const STREET: [u8; 4] = [206, 199, 176, 255];
const OUTSIDE: [u8; 4] = [8, 13, 23, 255];
const DARK: [u8; 4] = [5, 14, 24, 255];

/// A square around everything charted, the player and the inspected place,
/// kept inside the city where it fits.
pub(crate) fn charted_view(exploration: &Exploration, also: Option<Vec2>) -> Option<MapBounds> {
    let city = exploration.bounds()?;
    let mut lo = Vec2::splat(f32::MAX);
    let mut hi = Vec2::splat(f32::MIN);
    let cells = ht_map_view::FOG_SIZE;
    for y in 0..cells {
        for x in 0..cells {
            let p = city.point((Vec2::new(x as f32, y as f32) + 0.5) / cells as f32);
            if exploration.known(p) {
                (lo, hi) = (lo.min(p), hi.max(p));
            }
        }
    }
    for p in exploration.player.into_iter().chain(also) {
        (lo, hi) = (lo.min(p), hi.max(p));
    }
    if lo.x > hi.x {
        return Some(city);
    }
    let whole = city.size().max_element();
    let span = ((hi - lo).max_element() * 1.12).max(MIN_SPAN).min(whole);
    let half = Vec2::splat(span * 0.5);
    let mut center = (lo + hi) * 0.5;
    for axis in 0..2 {
        let (min, max) = (city.min[axis] + half[axis], city.max[axis] - half[axis]);
        center[axis] = if min <= max {
            center[axis].clamp(min, max)
        } else {
            (city.min[axis] + city.max[axis]) * 0.5
        };
    }
    Some(MapBounds { min: center - half, max: center + half })
}

/// The baked 160 x 160 overview, smoothed because the zoomed view enlarges it.
fn ground_color(base: &[[u8; 4]], uv: Vec2) -> Vec3 {
    let at = (Vec2::new(uv.x, 1. - uv.y) * 160. - 0.5).clamp(Vec2::ZERO, Vec2::splat(159.));
    let (cell, t) = (at.floor(), at.fract());
    let pixel = |dx: f32, dy: f32| {
        let (x, y) = ((cell.x + dx).min(159.) as usize, (cell.y + dy).min(159.) as usize);
        let c = base.get(y * 160 + x).copied().unwrap_or([60, 90, 70, 255]);
        Vec3::new(c[0].into(), c[1].into(), c[2].into())
    };
    pixel(0., 0.)
        .lerp(pixel(1., 0.), t.x)
        .lerp(pixel(0., 1.).lerp(pixel(1., 1.), t.x), t.y)
}

/// Everything that only changes when the player charts more ground.
pub(crate) fn minimap_ground(
    exploration: &Exploration,
    terrain: &TerrainCache,
    view: MapBounds,
) -> MinimapImage {
    let mut image = ground(exploration, &terrain.minimap, view);
    for street in &terrain.streets.shared {
        image.segments(&street.segments, exploration, STREET);
    }
    image
}

fn ground(exploration: &Exploration, base: &[[u8; 4]], view: MapBounds) -> MinimapImage {
    let projection = MiniProjection::new(view);
    let city = exploration.bounds().unwrap_or(view);
    let mut pixels = Vec::with_capacity(MINI * MINI * 4);
    for y in 0..MINI {
        for x in 0..MINI {
            let p = projection.unproject(Vec2::new(x as f32, y as f32));
            pixels.extend(if !city.contains(p) {
                OUTSIDE
            } else if exploration.known(p) {
                let light = if exploration.visible(p) { 1. } else { 0.55 };
                let c = ground_color(base, city.uv(p)) * light;
                [c.x as u8, c.y as u8, c.z as u8, 255]
            } else if (x + y) % 8 == 0 {
                UNCHARTED_HATCH
            } else {
                UNCHARTED
            });
        }
    }
    MinimapImage { pixels, projection }
}

/// Pull a mark that lies outside the view onto its edge.
fn to_edge(p: Vec2, view: MapBounds) -> Vec2 {
    let inset = view.size() * 0.03;
    p.clamp(view.min + inset, view.max - inset)
}

/// The marks that move, painted over a copy of the ground.
pub(crate) fn minimap_pixels(
    state: &UiState,
    exploration: &Exploration,
    terrain: &TerrainCache,
    camera: &Camera,
    tf: &GlobalTransform,
    window: &Window,
    view: MapBounds,
    ground: &[u8],
) -> Vec<u8> {
    let mut image = MinimapImage { pixels: ground.to_vec(), projection: MiniProjection::new(view) };
    let g = &state.game;
    let shown = || {
        g.map()
            .nodes
            .iter()
            .filter(|node| map_place_visible(state, node, exploration, terrain))
            .map(|node| (node, map_point(node, terrain)))
    };
    for (_, p) in shown().filter(|(_, p)| exploration.known(*p)) {
        image.dot(p, 1, [205, 216, 220, 255]);
    }
    image.view_footprint(
        camera,
        tf,
        [
            Vec2::new(0., TOP),
            Vec2::new(window.width() - RIGHT, TOP),
            Vec2::new(window.width() - RIGHT, window.height() - CARD_PEEK),
            Vec2::new(0., window.height() - CARD_PEEK),
        ],
        terrain.navigation_height.max(MAP_HEIGHT),
        [150, 165, 176, 255],
    );
    image.segments(&terrain.route_segments, exploration, [255, 213, 65, 255]);
    image.segments(&terrain.ride_segments, exploration, [0, 235, 235, 255]);
    // Marks people look for go on top, outlined so they read on any ground.
    for (node, p) in shown() {
        if exploration.visible(p) && (g.node_enemies.contains_key(&node.id) || g.police == node.id) {
            // On the player's own stop it shows as a ring around their dot.
            let size = if exploration.player == Some(p) { 8 } else { 4 };
            image.dot(p, size + 2, DARK);
            image.dot(
                p,
                size,
                if g.police == node.id { [100, 160, 255, 255] } else { [255, 90, 80, 255] },
            );
        }
        if node.id == g.map().exit {
            // The goal is public: point towards it even when it is out of view.
            let p = to_edge(p, view);
            image.dot(p, 6, DARK);
            image.cross(p, 4, [255, 210, 65, 255]);
            image.dot(p, 2, [255, 210, 65, 255]);
        }
    }
    if let Some(player) = exploration.player {
        image.dot(player, 6, DARK);
        image.dot(player, 5, [245, 250, 250, 255]);
        image.dot(player, 3, [50, 225, 235, 255]);
    }
    image.pixels
}

pub(crate) fn handle_minimap(
    buttons: Res<ButtonInput<MouseButton>>,
    exploration: Res<Exploration>,
    navigation: Res<NavigationView>,
    mut cam: ResMut<CameraControl>,
    minimaps: Query<&RelativeCursorPosition, With<Minimap>>,
) {
    if !buttons.pressed(MouseButton::Left) {
        return;
    }
    let (Some(city), Some(view)) = (exploration.bounds(), navigation.charted) else {
        return;
    };
    for cursor in &minimaps {
        if cursor.cursor_over()
            && let Some(uv) = cursor.normalized
        {
            let p = MiniProjection::new(view).unproject((uv + Vec2::splat(0.5)) * MINI as f32);
            cam.target = Some(p.clamp(city.min, city.max));
            cam.pan = Vec2::ZERO;
            cam.press = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const CITY: MapBounds = MapBounds { min: Vec2::ZERO, max: Vec2::new(9000., 6000.) };

    fn explored(points: &[Vec2]) -> Exploration {
        let mut exploration = Exploration::default();
        for p in points {
            exploration.reveal(1, "city".into(), CITY, *p);
        }
        exploration
    }

    #[test]
    fn the_view_zooms_to_charted_ground_and_grows_with_it() {
        let start = explored(&[Vec2::new(3000., 3000.)]);
        let near = charted_view(&start, None).unwrap();
        assert!(near.size().x < CITY.size().x / 4.);
        assert!((near.size().x - near.size().y).abs() < 0.1);
        let later = explored(&[Vec2::new(3000., 3000.), Vec2::new(6000., 3000.)]);
        let wide = charted_view(&later, None).unwrap();
        assert!(wide.size().x > near.size().x);
        assert!(wide.contains(Vec2::new(3000., 3000.)) && wide.contains(Vec2::new(6000., 3000.)));
        assert!(charted_view(&start, Some(Vec2::new(8000., 500.))).unwrap().contains(Vec2::new(8000., 500.)));
    }

    #[test]
    fn a_view_in_the_corner_stays_inside_the_city() {
        let view = charted_view(&explored(&[Vec2::new(60., 60.)]), None).unwrap();
        assert!(view.min.cmpge(CITY.min).all() && view.max.cmple(CITY.max).all());
    }

    #[test]
    fn uncharted_ground_gives_nothing_away() {
        let exploration = explored(&[Vec2::new(3000., 3000.)]);
        let view = charted_view(&exploration, None).unwrap();
        let image = ground(&exploration, &vec![[200, 10, 200, 255]; 160 * 160], view);
        for (i, pixel) in image.pixels.chunks_exact(4).enumerate() {
            let p = image.projection.unproject(Vec2::new((i % MINI) as f32, (i / MINI) as f32));
            if !exploration.known(p) {
                assert!(pixel == UNCHARTED || pixel == UNCHARTED_HATCH, "{pixel:?}");
            }
        }
    }
}
