//! Which route, building outline and boarding stops to highlight on the map.
use crate::prelude::*;

pub(crate) fn describe_route_overlay(
    state: Res<UiState>,
    terrain: Res<TerrainCache>,
    exploration: Res<Exploration>,
    motion: Res<TravelMotion>,
    mut overlay: ResMut<RouteOverlay>,
    mut key_cache: Local<String>,
) {
    // The selected destination is a footprint, not just a pin above anonymous scenery.
    overlay.outlines.clear();
    overlay.pins.clear();
    overlay.outline_color = GOLD;
    if let Some(node) = state
        .inspected
        .as_deref()
        .and_then(|id| state.game.map().node(id))
        && exploration.known(world(node.pos))
        && let Some(building) = &node.building
    {
        for ring in &building.rings {
            overlay.outlines.push(
                ring.iter()
                    .map(|p| world(*p).extend(building.roof_z + 0.6))
                    .collect(),
            );
        }
        overlay.pins.push((
            world(building.access).extend(building.access_z + 1.),
            GOLD,
        ));
    }
    for point in &terrain.boarding_markers {
        if exploration.known(Vec2::new(point[0], point[1])) {
            overlay.pins.push((Vec3::from(*point), PLAYER_COLOR));
        }
    }
    overlay.route_color = if state.game.travel_mode == ht_core::data::TravelMode::Transit {
        PLAYER_COLOR
    } else {
        GOLD
    };
    if motion.busy()
        || !matches!(
            state.game.phase,
            Phase::Bus | Phase::Move { .. } | Phase::Node
        )
    {
        overlay.clear_route();
        *key_cache = String::new();
        return;
    }
    let Some(to) = state
        .inspected
        .as_deref()
        .filter(|id| *id != state.game.position)
    else {
        overlay.clear_route();
        *key_cache = String::new();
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
    if *key_cache != key {
        *key_cache = key;
        overlay.set_route(
            from,
            terrain.travel_groups(&state.game, &state.game.position, to),
        );
    }
}
