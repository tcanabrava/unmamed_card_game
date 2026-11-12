# Building-based playable maps

The default city now has 100 playable building destinations. `--difficulty easy`
selects 50; `--difficulty hard` selects 150. Each larger catalogue contains the
smaller one. These are three offline maps, not a runtime sampling operation.
Difficulty also selects resource presets from `assets/data/difficulties.json`.
Normal inherits `config.json`; Easy starts with more resources and support, Hard
with less. Movement distances, encounter rules and deadlines are shared. See
[BALANCE.md](../BALANCE.md) for the values and bot comparisons.

`playable_source.json` records the cached OSM snapshot SHA256, source node/way IDs,
walking-road classes, building way/relation IDs, footprints and mapped entrances.
Its coordinate registration matches `sources.json` and `luxembourg.json`.

Selection reserves chapter references, essential housing tiers, food, work and study
venues. Remaining destinations use a seeded ordering with geographic and purpose
coverage. Each selected building is unique and has access to the largest connected
walking network. Mapped main entrances are preferred, then other mapped entrances;
otherwise access is estimated from the outer footprint boundary. Connectors that
cut through mapped buildings, water polygons or surface railway lines are rejected;
if a main entrance cannot connect safely, another mapped entrance is tried before
estimation. The inspector distinguishes all three cases and shows estimated gaps.
`access-audit-easy.json`, `access-audit-normal.json` and `access-audit-hard.json` record
source entrance/way IDs and mark estimated or long-gap connections for human review.
These checks do not establish permission to enter or detect every unmapped gate. The maximum gap
to the street is 12 map units (about 29 metres). This estimates access, not permission
to enter a building. Fictional uses of real buildings are labelled as game venues.

The walking graph uses shared **OSM node IDs**, so crossing lines do not create
junctions across railways or bridges. Railways, motorways/trunks, construction,
explicit foot prohibitions and private/no-access roads are excluded. Cycleways
require explicit foot permission. Tunnels are excluded to match the available
surface renderer. This is a conservative game network, not a navigation service;
barriers and local access conditions may be missing from the snapshot.

Dijkstra runs once per selected building during preparation. Direct shortest street
paths are retained for every pair, sharing road geometry by index. Only their union
participates in gameplay; other streets and railways remain visual scenery. A small
nearby-destination graph plus a spanning tree supplies connected actor neighbours.
Player travel and preview use the direct street-distance tables, not that actor graph.
One movement point covers 750 metres, rounding the total journey up once. Adding
intermediate destinations therefore does not make the same trip more expensive.

The Gare–Place de Paris regression is 551 metres and one movement point in this
snapshot, without the previous forced chain of schematic stops. Building access
choices, rather than station/square label positions, define the endpoints.

All chapter and event IDs remain compatible. The old `belval` ID now represents a
clearly fictional local thesis office; it does not place the real Belval campus
inside Luxembourg City. `legacy_game_city.json` retains narrative references and
the original GIS crop registration, not the active gameplay graph.

## Rebuild offline

After an explicit GIS refresh (or with the cached raw OSM file already present):

```sh
# Requires osmium from tools/gis-requirements.txt; neither command downloads maps.
python tools/prepare_playable_source.py
python tools/prepare_transit.py
python tools/generate_playable_city.py --seed 1867
RUSTC_WRAPPER= cargo build --release --offline
```

The preparation seed is separate from `--seed` for game dice. Change the preparation
seed to build different reproducible destination catalogues. Normal Cargo builds
consume the checked-in generated city files, validate them, bake terrain and shared
route ribbons, and compress the embedded assets. They need no Python or network.

Validation checks unique buildings, complete symmetric distance tables, complete
pair routes, valid geometry and indices, connectivity, and agreement between route
lengths and movement distances. Tests also check all three counts, nested selections,
essential services, movement-budget enforcement, density-independent journey costs,
source crossing topology and the Gare–Place de Paris journey.
