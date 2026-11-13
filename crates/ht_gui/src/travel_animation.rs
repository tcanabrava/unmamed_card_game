//! The rules commit a journey once; this resource only presents the cached street path.
use crate::prelude::*;
#[derive(Resource, Default)]
pub(crate) struct TravelMotion {
    identity: Option<(usize, u64, usize)>,
    node: String,
    pub position: Option<Vec3>,
    path: Vec<Vec3>,
    lengths: Vec<f32>,
    elapsed: f32,
    duration: f32,
    hops: f32,
    reveal_elapsed: f32,
    pub reveal_due: bool,
}
impl TravelMotion {
    pub fn busy(&self) -> bool {
        self.elapsed < self.duration
    }
    fn start(&mut self, path: Vec<Vec3>) {
        self.lengths = vec![0.];
        for pair in path.windows(2) {
            self.lengths
                .push(self.lengths.last().unwrap() + pair[0].distance(pair[1]));
        }
        let length = *self.lengths.last().unwrap_or(&0.);
        self.path = path;
        self.elapsed = 0.;
        self.duration = if length < 0.01 {
            0.
        } else {
            (0.35 + length / 180.).clamp(0.4, 4.)
        };
        self.hops = (length / 35.).ceil().clamp(2., 20.);
        self.position = self.path.first().copied();
    }
    fn advance(&mut self, dt: f32) {
        if !self.busy() {
            return;
        }
        self.elapsed = (self.elapsed + dt.max(0.)).min(self.duration);
        if !self.busy() {
            self.position = self.path.last().copied();
            return;
        }
        let step = self.elapsed / self.duration * self.hops;
        let part = step.fract();
        let eased = part * part * (3. - 2. * part);
        let progress = (step.floor() + eased) / self.hops;
        let base = sample(&self.path, &self.lengths, progress);
        self.position = Some(base + Vec3::Z * (part * std::f32::consts::PI).sin() * 18.);
    }
}
fn sample(path: &[Vec3], lengths: &[f32], progress: f32) -> Vec3 {
    let distance = lengths.last().copied().unwrap_or(0.) * progress.clamp(0., 1.);
    let end = lengths
        .partition_point(|v| *v < distance)
        .clamp(1, path.len() - 1);
    let fraction = (distance - lengths[end - 1]) / (lengths[end] - lengths[end - 1]).max(0.0001);
    path[end - 1].lerp(path[end], fraction)
}
/// Each cached road may be stored in either direction. Preserve its intermediate corners.
pub(crate) fn order_travel_path(
    from: Vec3,
    to: Vec3,
    groups: Vec<Vec<[[f32; 3]; 2]>>,
) -> Vec<Vec3> {
    let mut result = vec![from];
    for group in groups {
        if group.is_empty() {
            continue;
        }
        let current = *result.last().unwrap();
        let reverse = current.distance_squared(Vec3::from(group.last().unwrap()[1]))
            < current.distance_squared(Vec3::from(group[0][0]));
        let segments: Vec<_> = if reverse {
            group.into_iter().rev().map(|s| [s[1], s[0]]).collect()
        } else {
            group
        };
        for segment in segments {
            for point in segment.map(Vec3::from) {
                if result.last().unwrap().distance_squared(point) > 0.001 {
                    result.push(point);
                }
            }
        }
    }
    if result.last().unwrap().distance_squared(to) > 0.001 {
        result.push(to);
    }
    if result.len() == 1 {
        result.push(to);
    }
    result
}
fn roof_position(game: &Game, terrain: &TerrainCache, id: &str) -> Option<Vec3> {
    let node = game.map().node(id)?;
    Some(
        map_point(node, terrain).extend(
            node.building
                .as_ref()
                .map_or(terrain.navigation_height.max(MAP_HEIGHT), |b| b.roof_z + 6.),
        ),
    )
}
pub(crate) fn update_travel_motion(
    time: Res<Time>,
    mut motion: ResMut<TravelMotion>,
    terrain: Res<TerrainCache>,
    mut state: ResMut<UiState>,
) {
    let game = &state.game;
    let identity = (Arc::as_ptr(&state.data) as usize, game.seed, game.map_index);
    let Some(destination) = roof_position(game, &terrain, &game.position) else {
        return;
    };
    if motion.identity != Some(identity) {
        motion.identity = Some(identity);
        motion.node = game.position.clone();
        motion.position = Some(destination);
        motion.path.clear();
        motion.elapsed = 0.;
        motion.duration = 0.;
        return;
    }
    if motion.node != game.position {
        let from = motion.position.unwrap_or(destination);
        let groups = terrain.travel_groups(game, &motion.node, &game.position);
        motion.start(order_travel_path(from, destination, groups));
        motion.node = game.position.clone();
        state.dirty = true;
    }
    let was_busy = motion.busy();
    motion.advance(time.delta_secs());
    motion.reveal_elapsed += time.delta_secs();
    motion.reveal_due = !motion.busy() || motion.reveal_elapsed >= 0.08;
    if motion.reveal_due {
        motion.reveal_elapsed = 0.;
    }
    if was_busy && !motion.busy() {
        state.dirty = true;
        state.recenter = true;
    }
}
#[derive(Component)]
pub(crate) struct MovingPlayerMarker;
pub(crate) fn position_moving_player(
    motion: Res<TravelMotion>,
    mut markers: Query<&mut Transform, With<MovingPlayerMarker>>,
) {
    if let Some(position) = motion.position {
        for mut transform in &mut markers {
            transform.translation = position;
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn path_keeps_street_corners_and_orients_reverse_roads() {
        let path = order_travel_path(
            Vec3::ZERO,
            Vec3::new(100., 100., 0.),
            vec![
                vec![[[100., 0., 0.], [0., 0., 0.]]],
                vec![[[100., 100., 0.], [100., 0., 0.]]],
            ],
        );
        assert_eq!(
            path,
            vec![
                Vec3::ZERO,
                Vec3::new(100., 0., 0.),
                Vec3::new(100., 100., 0.)
            ]
        );
        let lengths = [0., 100., 200.];
        assert_eq!(sample(&path, &lengths, 0.75), Vec3::new(100., 50., 0.));
    }
    #[test]
    fn piece_hops_and_lands_exactly_without_overshooting() {
        let mut motion = TravelMotion::default();
        motion.start(vec![Vec3::ZERO, Vec3::new(100., 0., 0.)]);
        motion.advance(0.06);
        assert!(motion.busy());
        let p = motion.position.unwrap();
        assert!(p.x > 0. && p.x < 100. && p.z > 0.);
        motion.advance(100.);
        assert!(!motion.busy());
        assert_eq!(motion.position, Some(Vec3::new(100., 0., 0.)));
    }
}
