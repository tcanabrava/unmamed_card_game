# Baked city assets

`cargo build --release` runs `crates/ht_gui/build.rs` automatically. It generates
semantic terrain, building heights, convex building hulls, courtyard holes,
triangulated roofs and extruded walls. Each seasonal ground texture is also
rendered during the build and stored with lossless run-length compression.

The generated binary assets live in Cargo's `OUT_DIR` under `target/` and are
embedded into the game executable. No generated files need to be committed or
copied when distributing the executable. Cargo rebuilds them when city data or
terrain code changes. Maps with identical geometry share an asset even when their
enemies or chapter details differ.

Runtime code decodes and uploads the baked meshes and the selected seasonal ground,
then applies a seasonal building palette. It never generates terrain, traces
building boundaries, computes hulls, or triangulates roofs. Camera zoom does not
rebuild geometry. A hull fills a building's concave exterior recesses; enclosed
courtyards remain separate holes.

For custom game data, bake that data before running with `--data`:

```sh
HT_CITY_DATA="/absolute/path/to/custom/data" cargo build --release
./target/release/hostile_takeover --data /absolute/path/to/custom/data
```

A geometry fingerprint detects custom maps that do not match the embedded assets
and reports that a rebuild is required. Changes to labels and enemies do not
invalidate geometry.

Verify the geometry and asset round trip with:

```sh
cargo test --release -p ht_terrain
```
