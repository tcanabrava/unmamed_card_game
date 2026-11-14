//! Animated dotted selection arcs. Presentation never advances game randomness.
use crate::prelude::*;

fn arc_point(from: Vec3, to: Vec3, t: f32) -> Vec3 {
    let delta = to - from;
    let distance = delta.truncate().length();
    let side = Vec3::new(-delta.y, delta.x, 0.).normalize_or_zero();
    let bend = side * distance.min(600.) * 0.10 + Vec3::Z * (distance * 0.18).clamp(12., 120.);
    from.lerp(to, t) + bend * (4. * t * (1. - t))
}

pub(crate) fn draw_selected_route(
    mut gizmos: Gizmos,
    state: Res<UiState>,
    terrain: Res<TerrainCache>,
    exploration: Res<Exploration>,
    time: Res<Time>,
    motion: Res<TravelMotion>,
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
    let stops = shortest_route(state.game.map(), &state.game.position, to);
    let color = if state.game.travel_mode == ht_core::data::TravelMode::Transit {
        PLAYER_COLOR
    } else {
        GOLD
    };
    for pair in stops.windows(2) {
        let points: Option<Vec<_>> =
            pair.iter()
                .map(|id| {
                    let node = state.game.map().node(id)?;
                    Some(
                        map_point(node, &terrain).extend(
                            node.building.as_ref().map_or(
                                terrain.navigation_height.max(MAP_HEIGHT) + 4.,
                                |building| building.roof_z + 8.,
                            ),
                        ),
                    )
                })
                .collect();
        let Some(points) = points else {
            continue;
        };
        let count = (points[0].distance(points[1]) / 12.).ceil().clamp(2., 180.) as usize;
        let phase = (time.elapsed_secs() * 2.).fract();
        for index in 0..count {
            let t = (index as f32 + phase) / count as f32;
            let point = arc_point(points[0], points[1], t);
            // A selected arc must never chart or expose places through fog.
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
    fn arcs_connect_the_endpoints_and_lift_between_them() {
        let from = Vec3::new(0., 0., 10.);
        let to = Vec3::new(100., 0., 20.);
        assert_eq!(arc_point(from, to, 0.), from);
        assert_eq!(arc_point(from, to, 1.), to);
        let middle = arc_point(from, to, 0.5);
        assert!(middle.z > from.z.max(to.z));
        assert!(middle.y > 0.);
        assert!(arc_point(from, to, 0.6).x > arc_point(from, to, 0.5).x);
    }
}
