//! Straight road ribbons, baked from graph edges and district street grids.
/// Road decks sit above the water overlay (terrain + 0.8).
/// Route highlights must in turn sit above this surface.
pub const SURFACE_HEIGHT: f32 = 1.2;

use crate::{Cell, Terrain};
use ht_map::{EdgeKind, Map};
use std::collections::BTreeSet;

#[derive(Debug)]
pub struct RoadSegment {
    pub a: [f32; 2],
    pub b: [f32; 2],
    pub width: f32,
}

/// Recover the analytic district grid directions used by the semantic generator.
/// The semantic mask clips each straight line to existing streets; it does not
/// supply the line's direction, so its stair steps never become mesh vertices.
pub fn road_segments(map: &Map, terrain: &Terrain, seed: u64) -> Vec<RoadSegment> {
    let mut roads = Vec::new();
    let mut angles = BTreeSet::new();
    for node in &map.nodes {
        let district = node.district.as_deref().unwrap_or("");
        let hash = district
            .bytes()
            .fold(0i64, |h, b| h.wrapping_mul(31).wrapping_add(b as i64));
        let angle = (crate::noise::hash01(seed ^ 41, hash, 0) - 0.5) * 0.9;
        angles.insert(angle.to_bits());
    }
    for bits in angles {
        let (sin, cos) = f32::from_bits(bits).sin_cos();
        // Grid periods used by OldTown, Urban, Suburb and Towers/Campus.
        // Shared multiples are visited only once, avoiding coplanar duplicates.
        for axis in 0..2 {
            let periods: &[i32] = if axis == 0 {
                &[7, 10, 11, 15]
            } else {
                &[7, 10, 13]
            };
            let mut lo = [f32::MAX; 2];
            let mut hi = [f32::MIN; 2];
            for x in [0.0, terrain.width as f32] {
                for y in [0.0, terrain.height as f32] {
                    let p = [x * cos + y * sin, y * cos - x * sin];
                    for i in 0..2 {
                        lo[i] = lo[i].min(p[i]);
                        hi[i] = hi[i].max(p[i]);
                    }
                }
            }
            let mut offsets = BTreeSet::new();
            for period in periods {
                for k in (lo[axis] / *period as f32).floor() as i32
                    ..=(hi[axis] / *period as f32).ceil() as i32
                {
                    offsets.insert(k * period);
                }
            }
            let along = 1 - axis;
            for offset in offsets {
                let point = |t: f32| {
                    let mut p = [0.0; 2];
                    p[axis] = offset as f32 + 0.5;
                    p[along] = t;
                    [p[0] * cos - p[1] * sin, p[0] * sin + p[1] * cos]
                };
                let mut start = None;
                let step = 0.4;
                let steps = ((hi[along] - lo[along]) / step).ceil() as usize;
                for i in 0..=steps {
                    let t = lo[along] + i as f32 * step;
                    let p = point(t);
                    // Sampling the four nearest cells prevents the raster's
                    // alternating diagonal coverage from breaking a straight line.
                    let street = i < steps
                        && [p[0].floor() as i32, p[0].ceil() as i32]
                            .into_iter()
                            .any(|x| {
                                [p[1].floor() as i32, p[1].ceil() as i32]
                                    .into_iter()
                                    .any(|y| {
                                        let grid = if axis == 0 {
                                            x as f32 * cos + y as f32 * sin
                                        } else {
                                            y as f32 * cos - x as f32 * sin
                                        };
                                        x >= 0
                                            && y >= 0
                                            && (x as usize) < terrain.width
                                            && (y as usize) < terrain.height
                                            && grid.floor() as i32 == offset
                                            && (p[0] - x as f32).hypot(p[1] - y as f32) <= 1.0
                                            && matches!(
                                                terrain.cell(x as usize, y as usize),
                                                Cell::Street
                                            )
                                    })
                            });
                    if street {
                        start.get_or_insert(t);
                    } else if let Some(begin) = start.take() {
                        // Perpendicular crossings and isolated pixels are too
                        // short to represent a street in this grid direction.
                        if t - begin >= 4.0 {
                            let world = |p: [f32; 2]| {
                                [
                                    terrain.origin[0] + (p[0] + 0.5) * terrain.texel,
                                    terrain.origin[1] + (p[1] + 0.5) * terrain.texel,
                                ]
                            };
                            roads.push(RoadSegment {
                                a: world(point(begin - step * 0.5)),
                                b: world(point(t - step * 0.5)),
                                width: terrain.texel,
                            });
                        }
                    }
                }
            }
        }
    }
    for edge in &map.edges {
        let (Some(a), Some(b)) = (map.node(&edge.a), map.node(&edge.b)) else {
            continue;
        };
        if crate::geom::dist2(a.pos, b.pos) < 1e-6 {
            continue;
        }
        let width = match edge.kind {
            EdgeKind::Walk => 4.8,
            EdgeKind::Bus => 6.8,
            EdgeKind::Train => 7.2,
            EdgeKind::Tram => 4.4,
        };
        roads.push(RoadSegment {
            a: a.pos,
            b: b.pos,
            width,
        });
    }
    roads
}

/// A constant-width segment and round end caps. Coordinates are world-space,
/// with map y inverted; all triangles face upward. End caps close junction gaps.
pub fn road_triangles(road: &RoadSegment) -> Vec<[[f32; 3]; 3]> {
    road_triangles_with_caps(road, 8)
}

pub fn road_triangles_with_caps(road: &RoadSegment, caps: usize) -> Vec<[[f32; 3]; 3]> {
    road_piece_triangles(road, [road.a, road.b], [caps; 2])
}

/// Use the original road's direction for every piece so both sides of each
/// subdivision share exactly the same vertices after sampling elevation.
pub(crate) fn road_piece_triangles(
    road: &RoadSegment,
    [start, end]: [[f32; 2]; 2],
    caps: [usize; 2],
) -> Vec<[[f32; 3]; 3]> {
    let a = [start[0], -start[1]];
    let b = [end[0], -end[1]];
    let dx = road.b[0] - road.a[0];
    let dy = -road.b[1] + road.a[1];
    let length = dx.hypot(dy);
    if length < 1e-6 || road.width <= 0.0 || start == end {
        return Vec::new();
    }
    let radius = road.width * 0.5;
    let n = [-dy / length * radius, dx / length * radius];
    let p = |c: [f32; 2], side: f32| [c[0] + n[0] * side, c[1] + n[1] * side, SURFACE_HEIGHT];
    let mut triangles = vec![
        [p(a, -1.), p(b, -1.), p(b, 1.)],
        [p(a, -1.), p(b, 1.), p(a, 1.)],
    ];
    if caps == [0, 0] {
        return triangles;
    }
    let angle = dy.atan2(dx);
    for (center, begin, caps) in [
        (a, angle + std::f32::consts::FRAC_PI_2, caps[0]),
        (b, angle - std::f32::consts::FRAC_PI_2, caps[1]),
    ] {
        for i in 0..caps {
            let rim = |i: usize| {
                let angle = begin + i as f32 * std::f32::consts::PI / caps as f32;
                [
                    center[0] + angle.cos() * radius,
                    center[1] + angle.sin() * radius,
                    SURFACE_HEIGHT,
                ]
            };
            triangles.push([[center[0], center[1], SURFACE_HEIGHT], rim(i), rim(i + 1)]);
        }
    }
    triangles
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn road_pieces_share_an_exact_edge_without_internal_caps() {
        let road = RoadSegment {
            a: [1147.614, 3362.399],
            b: [1138.659, 3349.846],
            width: 1.664,
        };
        let middle = [1143.1365, 3356.1226];
        let first = road_piece_triangles(&road, [road.a, middle], [4, 0]);
        let second = road_piece_triangles(&road, [middle, road.b], [0, 4]);
        assert_eq!(first.len() + second.len(), 12);
        assert_eq!(first[0][1], second[0][0]);
        assert_eq!(first[0][2], second[1][2]);
    }

    #[test]
    fn diagonal_ribbon_is_constant_width_with_upward_faces() {
        let road = RoadSegment {
            a: [10., 20.],
            b: [70., 80.],
            width: 6.,
        };
        let triangles = road_triangles(&road);
        assert_eq!(triangles.len(), 18);
        let origin = [road.a[0], -road.a[1]];
        let direction = [60.0_f32, -60.0_f32];
        let length = direction[0].hypot(direction[1]);
        for triangle in &triangles[..2] {
            for p in triangle {
                let distance =
                    ((p[0] - origin[0]) * direction[1] - (p[1] - origin[1]) * direction[0]).abs()
                        / length;
                assert!((distance - 3.0).abs() < 0.0001);
            }
        }
        for [a, b, c] in triangles {
            assert!((b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]) > 0.0);
            assert_eq!(a[2], SURFACE_HEIGHT);
        }
    }

    #[test]
    fn local_diagonal_street_is_recovered_as_a_long_straight_line() {
        let data =
            ht_core::GameData::load(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/data"))
                .unwrap();
        let mut map = data.maps[0].clone();
        map.nodes.truncate(1);
        map.edges.clear();
        let district = map.nodes[0].district.as_deref().unwrap_or("");
        let hash = district
            .bytes()
            .fold(0i64, |h, b| h.wrapping_mul(31).wrapping_add(b as i64));
        let (sin, cos) = ((crate::noise::hash01(1867 ^ 41, hash, 0) - 0.5) * 0.9).sin_cos();
        let terrain = Terrain {
            origin: [0.; 2],
            texel: 3.,
            width: 100,
            height: 100,
            cells: (0..100)
                .flat_map(|y| {
                    (0..100).map(move |x| {
                        if (x as f32 * cos + y as f32 * sin).floor() as i32 == 14 {
                            Cell::Street
                        } else {
                            Cell::Grass(0)
                        }
                    })
                })
                .collect(),
        };
        let roads = road_segments(&map, &terrain, 1867);
        assert!(
            roads
                .iter()
                .any(|road| crate::geom::dist2(road.a, road.b) > 150.0 * 150.0),
            "diagonal raster coverage must not fragment the street"
        );
        let ground = terrain.render_ground(crate::Season::Summer);
        let gray = crate::cell_color(Cell::Street, crate::Season::Summer);
        assert!(!ground.chunks_exact(4).any(|pixel| pixel[..3] == gray));
    }

    #[test]
    fn zero_length_road_produces_no_invalid_geometry() {
        assert!(
            road_triangles(&RoadSegment {
                a: [1., 1.],
                b: [1., 1.],
                width: 3.
            })
            .is_empty()
        );
    }
}
