# Baked city assets

`cargo build --release` runs `crates/ht_gui/build.rs` automatically. Luxembourg
uses checked-in elevation and OpenStreetMap inputs in `real_maps/luxembourg.json`.
No network, Python, or GIS packages are required for a normal build.

The build creates an indexed elevation mesh, seasonal ground textures, roofs and
foundation walls from OSM polygons, and gray road ribbons draped over the terrain.
Named places are embedded for hover tooltips. Roof height tags or floor counts
supply building heights. Buildings remain upright, with level roofs. All expensive
processing takes place during the build; runtime decodes and uploads the results.
Terrain bounds determine a navigation plane above the city for readable gameplay
markers, map picking, camera focus and labels. Camera zoom never rebuilds geometry.

Generated binary assets live in Cargo's `OUT_DIR` under `target/` and are embedded
in the executable. Cargo rebuilds them when prepared real-map inputs, game geometry
or terrain code changes. The four chapters share one city asset; seasonal palettes
and ground textures vary. No generated binaries need to be committed or copied.

For source URLs, licenses, coordinate limits, input refresh and GIS dependencies,
see [real_maps/README.md](real_maps/README.md). Scientific references are archived
under [papers/](papers/README.md).

Custom data can still use the procedural city generator for other city IDs. Bake
custom data before running it:

```sh
HT_CITY_DATA="/absolute/path/to/custom/data" cargo build --release
./target/release/hostile_takeover --data /absolute/path/to/custom/data
```

A geometry fingerprint detects maps that do not match embedded assets and reports
that a rebuild is required. Labels and enemy changes do not invalidate geometry.
Other cities need their own registered GIS input to use measured terrain.

```sh
cargo test --release --workspace
```
