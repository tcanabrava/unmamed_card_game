//! Which route, building outline and boarding stops to highlight on the map.
use crate::prelude::*;

#[derive(Default)]
pub(crate) struct RouteOverlayCache {
    map: Option<(usize, u64, usize)>,
    terrain_revision: u64,
    exploration_revision: u64,
    inspected: Option<String>,
    route: Option<(String, String, ht_core::data::TravelMode)>,
}

pub(crate) fn describe_route_overlay(
    state: Res<UiState>,
    terrain: Res<TerrainCache>,
    exploration: Res<Exploration>,
    motion: Res<TravelMotion>,
    mut overlay: ResMut<RouteOverlay>,
    mut ribbon: ResMut<crate::route_ribbon::RouteRibbon>,
    mut cache: Local<RouteOverlayCache>,
) {
    let map = (
        Arc::as_ptr(&state.data) as usize,
        state.game.seed,
        state.game.map_index,
    );
    let new_city = cache.map != Some(map) || cache.terrain_revision != terrain.revision;
    if new_city
        || terrain.is_changed()
        || cache.inspected != state.inspected
        || cache.exploration_revision != exploration.revision
    {
        cache.map = Some(map);
        cache.terrain_revision = terrain.revision;
        cache.exploration_revision = exploration.revision;
        cache.inspected.clone_from(&state.inspected);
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
        }
        for point in &terrain.boarding_markers {
            if exploration.known(Vec2::new(point[0], point[1])) {
                overlay.pins.push((Vec3::from(*point), PLAYER_COLOR));
            }
        }
    }
    let route_color = if state.game.travel_mode == ht_core::data::TravelMode::Transit {
        PLAYER_COLOR
    } else {
        GOLD
    };
    let from_id = state.game.position.as_str();
    if motion.busy() {
        // The pawn rolls up the ribbon it walks on; any other one is stale.
        let walking = cache
            .route
            .as_ref()
            .is_some_and(|(from, to, _)| from == from_id || to == from_id);
        if walking && let Some(at) = motion.position {
            ribbon.follow(at);
        } else if cache.route.take().is_some() {
            ribbon.clear();
        }
        return;
    }
    let can_preview = matches!(
        state.game.phase,
        Phase::Bus | Phase::Move { .. } | Phase::Node
    );
    let destination = state
        .inspected
        .as_deref()
        .filter(|id| *id != from_id && can_preview);
    let Some(to) = destination else {
        if cache.route.take().is_some() {
            ribbon.clear();
        }
        return;
    };
    let mode = state.game.travel_mode;
    if !new_city
        && cache
            .route
            .as_ref()
            .is_some_and(|(from, destination, old_mode)| {
                from == from_id && destination == to && *old_mode == mode
            })
    {
        return;
    }
    let Some(path) = travel_path(&state.game, &terrain, from_id, to) else {
        if cache.route.take().is_some() {
            ribbon.clear();
        }
        return;
    };
    cache.route = Some((from_id.to_owned(), to.to_owned(), mode));
    ribbon.show(path, route_color);
}
