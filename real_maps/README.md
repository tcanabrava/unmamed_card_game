# Luxembourg source maps

Normal Cargo builds use the checked-in `luxembourg.json`, with no network or GIS
Python dependency. `crates/ht_gui/build.rs` transforms it into embedded terrain,
road and building meshes and seasonal ground textures. Runtime only loads assets.

## Inputs and provenance

- **Bare-earth elevations:** Luxembourg ACT, BD-L-Lidar 2024, MNT cloud-optimized
  GeoTIFF, EPSG:2169, CC0. [Official dataset](https://data.public.lu/fr/datasets/lidar-2024-releve-3d-du-territoire-luxembourgeois/).
  `raw/lidar-2024-catalog.json` records the original published resources.
  `raw/luxembourg-dtm.tif` is the registered, downsampled city crop (WGS84).
  HTTP range requests read the needed crop rather than downloading the 40 GB
  national raster. The prepared mesh samples this at 12 game units (about 29 m).
- **Roads, buildings, named places, water, woodland and parks:**
  © OpenStreetMap contributors, [ODbL 1.0](https://www.openstreetmap.org/copyright),
  from the [Geofabrik Luxembourg extract](https://download.geofabrik.de/europe/luxembourg.html).
  `raw/luxembourg.osm.pbf` is locally cached and excluded from Git.
- `sources.json` records exact source URLs, input and output SHA-256 checksums,
  WGS84 extent, projection registration, feature counts and elevation range.
- `luxembourg.json` contains the measured height grid and projected OSM geometry
  and POIs. OSM-derived portions are provided under ODbL 1.0; ACT elevation data
  is CC0. This file is an inspectable, reproducible database input, separate from
  game code.

[Terrain and road preview](terrain_preview.png) shows the measured input data;
it is not an in-game screenshot.

The game displays source attribution. At close zoom, hovering near an imported
named place shows its OSM name and type.

## Explicit data refresh

Install GIS tools in a disposable environment, then prepare inputs:

```sh
uv venv /tmp/ht-gis-venv
uv pip install --python /tmp/ht-gis-venv/bin/python -r tools/gis-requirements.txt
/tmp/ht-gis-venv/bin/python tools/fetch_real_maps.py
cargo build --release
```

Cached downloads and the elevation crop are reused. Pass `--refresh` explicitly
to replace them. Review changes to `sources.json` and `luxembourg.json` together.
The importer rejects missing elevations rather than inventing heights. It records
building height tags, falling back to levels × 3 m or three levels where absent.
OSM tunnels are omitted from the surface road layer. Bridge spans connect their
end elevations rather than following intermediate valley terrain.

## Coordinate and coverage limits

The visual city uses one registered geographic projection for elevation and OSM.
Vertical heights use the same metres-to-game-units scale as horizontal distances;
only a common altitude datum is subtracted. Buildings have level roofs with
foundations extending to the terrain. Roads are subdivided to follow its surface.
Ground colors distinguish mapped water, woodland and parks; other land is grass.
Complete buildings/areas and road segments inside the extent are imported;
features cut by the outer crop boundary are omitted.

The existing gameplay nodes and travel graph are curated approximations. In
particular, the original generator compressed remote southern locations onto the
board. Twelve landmarks and access/area references now have reviewed bindings in
`game_anchors.json` (see [anchor review notes](ANCHORS.md) and
[navigation controls](../NAVIGATION.md)). A mapped campus bus stop is identified
as campus access, not a university-building entrance. Other locations have **not**
been promoted to surveyed OSM coordinates.
The current geographic crop covers Luxembourg City and surroundings, not the
entire country or the real locations of the southern satellite towns. A future
geographic rewrite of the game graph must register those locations independently.

## Other cities

The Flatiron and Greenwich Village crop in `manhattan/` comes from the BBBike
New York OpenStreetMap extract (© OpenStreetMap contributors, ODbL 1.0) and the
USGS 3DEP elevation service. Its source URLs, bounds, and hashes are in
`manhattan/sources.json`.

Open a prepared crop in the visualizer without generating game destinations:

```sh
cargo run --release -p ht_gui --example map_viewer -- \
  --terrain real_maps/manhattan/terrain.json --zoom 1.1
```

To prepare another district, pass an OSM extract and an elevation raster that
cover the same area. Choose `CITY_ID` as a lowercase slug and use it for the
crop directory and the generated campaign. If the crops live outside the
repository, set `HT_REAL_CITY_DIR` to their absolute parent directory when
building the game.

```sh
python tools/prepare_city_crop.py --output "real_maps/$CITY_ID" \
  --osm "$OSM_EXTRACT" --dem "$ELEVATION_RASTER" --bbox WEST SOUTH EAST NORTH
python tools/prepare_playable_source.py --city-dir "real_maps/$CITY_ID" --osm "$OSM_EXTRACT"
```

Generate a campaign in a separate data directory using the prepared crop and
walking source. Manhattan includes both prepared inputs, so this step needs
only Python's standard library.

```sh
game_data="$(mktemp -d)"
python tools/generate_playable_city.py --city-dir real_maps/manhattan \
  --city-id manhattan --city-name 'Lower Manhattan' --output "$game_data"
HT_CITY_DATA="$game_data" cargo run --release --bin hostile_takeover -- --data "$game_data"
```

The generated campaign reuses the game's rules and chapter objectives. It
reserves buildings for the required roles, prefers mapped venues where their
type matches, labels invented uses as game venues, and builds the walking
routes from shared OSM node IDs. The three difficulties select 50, 100, and
150 connected destinations. The Manhattan prototype supplies walking routes.

### Manhattan Island overview

The visual crop in `manhattan-island/` includes the full island from the
Battery to Inwood. Geometry is filtered to the island outline, so neighboring
boroughs and New Jersey are outside the scene. OpenStreetMap and USGS 3DEP are
the geometry and elevation sources. The island outline comes from the NYC
Department of City Planning's Borough Boundaries dataset, clipped to the
shoreline. The exact sources, bounds, and hashes are in
`manhattan-island/sources.json`.

```sh
cargo run --release -p ht_gui --example map_viewer -- \
  --terrain real_maps/manhattan-island/terrain.json --fit
```

To regenerate, supply the source OSM extract, DEM crop, and Manhattan borough
GeoJSON to `tools/prepare_city_crop.py` with
`--bbox -74.026 40.695 -73.904 40.884 --island-outline path/to/manhattan.geojson`.
The importer uses the largest polygon in the GeoJSON. The island overview is
a visual crop. The walking campaign uses the separate Flatiron and Greenwich
Village crop.
