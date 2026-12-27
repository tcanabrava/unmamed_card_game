# Third-party material

Hostile Takeover is under the [MIT License](LICENSE). The following parts of
this repository come from others and keep their own terms:

| What | Where | Terms |
|---|---|---|
| Map data, © OpenStreetMap contributors | `real_maps/`, and the maps made from it in `assets/data/` | [ODbL 1.0](https://www.openstreetmap.org/copyright): keep the attribution, and share changed versions of the data under the ODbL |
| Luxembourg elevation (ACT, BD-L-Lidar 2024) | `real_maps/` and the maps made from it | CC0 |
| Manhattan elevation (USGS 3DEP) | `real_maps/manhattan*/` | Public domain, credit to the U.S. Geological Survey |
| DejaVu Sans | `assets/fonts/`, `crates/ht_dice_view/assets/` | [DejaVu / Bitstream Vera licence](assets/fonts/DejaVu-LICENSE.txt) |
| Scientific papers | `papers/*.pdf` | Copyright of their authors and publishers; not needed to build or play |

`real_maps/` records the exact sources in its `sources.json` files. Rust
dependencies, Bevy among them, are not part of this repository and have their
own licences.
