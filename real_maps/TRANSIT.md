# Static bus and tram routing

`transit_source.json` is prepared offline from the same OSM snapshot and projection
as the walking map. Services retain their route relation IDs, line references,
ordered stop positions, associated platforms, boarding/alighting restrictions and
vehicle-way geometry. One-way and explicit member directions are respected.

Routes with a source `fixme`, proposed/construction status or insufficient stop
positions are excluded. Links leaving the crop, missing geometry, disconnected
source ways or passing another member stop out of order are omitted. No straight
line is invented to bridge a missing service link. A route may therefore provide
only the subset that can be established from the snapshot.

Boarding platforms connect to the walking graph within 12 map units, using the same
building/water/rail obstacle checks as destination access. Stop positions are used
when no nearby associated node platform is available; these remain estimates.
Vehicle stops are service-specific graph nodes. Boarding and alighting edges obey
entry/exit-only roles. Vehicle links follow the ordered direction of the service.

Offline multimodal Dijkstra combines:

- actual walking metres on the street network;
- 750 effort-metres per boarding (one movement point);
- vehicle distance divided by five.

The combined effort is rounded up once at 750 per point, including transfers.
This is a **game movement cost**, not travel time, fare or a timetable. Only routes
with lower effort than walking are stored; otherwise the transit-enabled mode falls
back to walking. Different directions can have different routes and costs.

Choose **Walk** or **Walk + transit** before travelling. Changing the mode does not
roll dice or spend a turn. The inspector shows walking/riding distances, boardings
and service legs; unknown stop names remain hidden. Gold paints walking legs,
cyan paints rides, and circles mark mapped stop access. Fog continues to cover
unexplored geometry. The minimap uses the same colours.

Source connectivity is not proof that a service runs at a particular date/time.
Waiting, timetables, disruptions and fares are not simulated. The current source
crop and omissions are recorded in `transit_source.json`; this is not a live journey
planner. The terminal also supports `t` to switch modes before travel.

```sh
# Uses the cached raw OSM snapshot; requires osmium, no downloads.
python tools/prepare_transit.py
python tools/generate_playable_city.py
RUSTC_WRAPPER= cargo build --release --offline
```

Normal builds consume the checked-in prepared maps. Tests check directional travel,
boarding costs, entry/exit restrictions, geometry/cost agreement, movement-budget
changes and retention of walking for nearby journeys.
