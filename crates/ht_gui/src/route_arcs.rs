//! Animated road-following selection arcs. Presentation never advances rules randomness.
use crate::prelude::*;

/// Merge connected road pieces; never draw across geometry gaps.
fn route_sections(from: Vec3, groups: Vec<Vec<[[f32; 3]; 2]>>) -> Vec<Vec<Vec3>> {
    let mut sections = Vec::new();
    let mut current = from;
    for mut group in groups {
        if group.is_empty() {
            continue;
        }
        if current.distance_squared(Vec3::from(group.last().unwrap()[1]))
            < current.distance_squared(Vec3::from(group[0][0]))
        {
            group.reverse();
            for segment in &mut group {
                segment.swap(0, 1);
            }
        }
        let mut section: Vec<Vec3> = Vec::new();
        for segment in group {
            let [a, b] = segment.map(Vec3::from);
            if section
                .last()
                .is_some_and(|last| last.distance_squared(a) > 0.01)
            {
                if section.len() > 1 {
                    sections.push(std::mem::take(&mut section));
                } else {
                    section.clear();
                }
            }
            if section.is_empty() {
                section.push(a);
            }
            if section.last().unwrap().distance_squared(b) > 0.0001 {
                section.push(b);
            }
        }
        if section.len() > 1 {
            current = *section.last().unwrap();
            sections.push(section);
        }
    }
    let mut joined: Vec<Vec<Vec3>> = Vec::new();
    for section in sections {
        if let Some(previous) = joined.last_mut()
            && previous.last().unwrap().distance_squared(section[0]) <= 0.01
        {
            previous.extend(section.into_iter().skip(1));
        } else {
            joined.push(section);
        }
    }
    joined
        .into_iter()
        .map(|path| simplify_path(&path, 3.))
        .collect()
}

/// Iterative Ramer–Douglas–Peucker: the displayed path stays within the
/// tolerance of the source vertices, including elevation changes.
fn simplify_path(path: &[Vec3], tolerance: f32) -> Vec<Vec3> {
    if path.len() <= 2 {
        return path.to_vec();
    }
    let mut keep = vec![false; path.len()];
    keep[0] = true;
    keep[path.len() - 1] = true;
    let mut pending = vec![(0, path.len() - 1)];
    while let Some((start, end)) = pending.pop() {
        let delta = path[end] - path[start];
        let mut farthest = None;
        let mut maximum = tolerance * tolerance;
        for index in start + 1..end {
            let t = ((path[index] - path[start]).dot(delta) / delta.length_squared().max(1e-12))
                .clamp(0., 1.);
            let distance = path[index].distance_squared(path[start] + delta * t);
            if distance > maximum {
                maximum = distance;
                farthest = Some(index);
            }
        }
        if let Some(index) = farthest {
            keep[index] = true;
            pending.push((start, index));
            pending.push((index, end));
        }
    }
    path.iter()
        .zip(keep)
        .filter_map(|(point, keep)| keep.then_some(*point))
        .collect()
}
fn cumulative_lengths(path: &[Vec3]) -> Vec<f32> {
    let mut lengths = vec![0.];
    for pair in path.windows(2) {
        lengths.push(lengths.last().unwrap() + pair[0].distance(pair[1]));
    }
    lengths
}
/// Sample along the road, lifting only Z so the arc cannot cut a street corner.
fn arc_point(path: &[Vec3], lengths: &[f32], distance: f32) -> Vec3 {
    let length = *lengths.last().unwrap();
    let distance = distance.clamp(0., length);
    let end = lengths
        .partition_point(|value| *value < distance)
        .clamp(1, path.len() - 1);
    let t = (distance - lengths[end - 1]) / (lengths[end] - lengths[end - 1]).max(0.0001);
    let progress = distance / length.max(0.0001);
    path[end - 1].lerp(path[end], t)
        + Vec3::Z * (length * 0.18).clamp(3., 24.) * (4. * progress * (1. - progress))
}
#[derive(Default)]
pub(crate) struct RouteArcCache {
    key: String,
    sections: Vec<(Vec<Vec3>, Vec<f32>)>,
}
pub(crate) fn draw_selected_route(
    mut gizmos: Gizmos,
    state: Res<UiState>,
    terrain: Res<TerrainCache>,
    exploration: Res<Exploration>,
    time: Res<Time>,
    motion: Res<TravelMotion>,
    mut cache: Local<RouteArcCache>,
) {
    if motion.busy()
        || !matches!(
            state.game.phase,
            Phase::Bus | Phase::Move { .. } | Phase::Node
        )
    {
        return;
    }
    let Some(to) = state
        .inspected
        .as_deref()
        .filter(|id| *id != state.game.position)
    else {
        return;
    };
    let Some(node) = state.game.map().node(&state.game.position) else {
        return;
    };
    let from = map_point(node, &terrain).extend(
        node.building
            .as_ref()
            .map_or(terrain.navigation_height.max(MAP_HEIGHT), |building| {
                building.roof_z
            }),
    );
    let key = format!(
        "{:?}",
        (
            Arc::as_ptr(&state.data),
            state.game.seed,
            state.game.map_index,
            &state.game.position,
            to,
            state.game.travel_mode,
            terrain.navigation_height
        )
    );
    if cache.key != key {
        cache.key = key;
        cache.sections = route_sections(
            from,
            terrain.travel_groups(&state.game, &state.game.position, to),
        )
        .into_iter()
        .map(|path| {
            let lengths = cumulative_lengths(&path);
            (path, lengths)
        })
        .collect();
    }
    let color = if state.game.travel_mode == ht_core::data::TravelMode::Transit {
        PLAYER_COLOR
    } else {
        GOLD
    };
    let spacing = 10.;
    let phase = (time.elapsed_secs() * 24.).rem_euclid(spacing);
    for (path, lengths) in &cache.sections {
        let length = *lengths.last().unwrap();
        for index in 0..(length / spacing).ceil() as usize {
            let distance = index as f32 * spacing + phase;
            if distance > length {
                continue;
            }
            let point = arc_point(path, lengths, distance);
            if !exploration.known(point.truncate()) {
                continue;
            }
            gizmos
                .circle(Isometry3d::from_translation(point), 2., color)
                .resolution(8);
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn simplification_removes_collinear_points_and_small_wobbles_but_keeps_turns() {
        let path = vec![
            Vec3::ZERO,
            Vec3::new(10., 0., 0.),
            Vec3::new(20., 1., 0.),
            Vec3::new(30., 0., 0.),
        ];
        assert_eq!(simplify_path(&path, 3.), vec![path[0], path[3]]);
        let corner = vec![Vec3::ZERO, Vec3::new(30., 0., 0.), Vec3::new(30., 30., 0.)];
        assert_eq!(simplify_path(&corner, 3.), corner);
    }
    #[test]
    fn arcs_follow_corners_instead_of_cutting_across_them() {
        let path = vec![
            Vec3::ZERO,
            Vec3::new(100., 0., 0.),
            Vec3::new(100., 100., 0.),
        ];
        let lengths = cumulative_lengths(&path);
        assert_eq!(arc_point(&path, &lengths, 0.), path[0]);
        assert_eq!(arc_point(&path, &lengths, 200.), path[2]);
        assert_eq!(
            arc_point(&path, &lengths, 50.).truncate(),
            Vec2::new(50., 0.)
        );
        assert_eq!(
            arc_point(&path, &lengths, 150.).truncate(),
            Vec2::new(100., 50.)
        );
        assert!(arc_point(&path, &lengths, 100.).z > 0.);
    }
    #[test]
    fn sections_orient_reversed_roads_and_preserve_stop_boundaries_and_gaps() {
        let sections = route_sections(
            Vec3::ZERO,
            vec![
                vec![
                    [[100., 0., 0.], [50., 0., 0.]],
                    [[50., 0., 0.], [0., 0., 0.]],
                ],
                vec![
                    [[100., 0., 0.], [100., 50., 0.]],
                    [[100., 80., 0.], [100., 100., 0.]],
                ],
            ],
        );
        assert_eq!(sections.len(), 2);
        assert_eq!(
            sections[0],
            vec![
                Vec3::ZERO,
                Vec3::new(100., 0., 0.),
                Vec3::new(100., 50., 0.)
            ]
        );
        assert_eq!(sections[1][0].y, 80.);
        for section in sections {
            let lengths = cumulative_lengths(&section);
            assert_eq!(arc_point(&section, &lengths, 0.).z, section[0].z);
            assert_eq!(
                arc_point(&section, &lengths, *lengths.last().unwrap()).z,
                section.last().unwrap().z
            );
        }
    }
}
