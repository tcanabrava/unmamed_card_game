//! The rules commit a journey once; this starts its presentation along the cached street path.
use crate::prelude::*;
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
/// The street path between two stops, from roof to roof.
pub(crate) fn travel_path(
    game: &Game,
    terrain: &TerrainCache,
    from: &str,
    to: &str,
) -> Option<Vec<Vec3>> {
    Some(order_travel_path(
        roof_position(game, terrain, from)?,
        roof_position(game, terrain, to)?,
        terrain.travel_groups(game, from, to),
    ))
}

pub(crate) fn update_travel_motion(
    time: Res<Time>,
    mut motion: ResMut<TravelMotion>,
    terrain: Res<TerrainCache>,
    mut state: ResMut<UiState>,
    // The run and chapter being shown, and the stop the piece last stood on.
    mut followed: Local<(Option<(usize, u64, usize)>, String)>,
) {
    let game = &state.game;
    let identity = (Arc::as_ptr(&state.data) as usize, game.seed, game.map_index);
    let Some(destination) = roof_position(game, &terrain, &game.position) else {
        return;
    };
    if followed.0 != Some(identity) {
        followed.0 = Some(identity);
        followed.1 = game.position.clone();
        motion.place(destination);
        return;
    }
    if followed.1 != game.position {
        let from = motion.position.unwrap_or(destination);
        let groups = terrain.travel_groups(game, &followed.1, &game.position);
        motion.start(order_travel_path(from, destination, groups));
        followed.1 = game.position.clone();
        state.dirty = true;
    }
    let was_busy = motion.busy();
    motion.tick(time.delta_secs());
    if was_busy && !motion.busy() {
        state.dirty = true;
        state.recenter = true;
    }
}
