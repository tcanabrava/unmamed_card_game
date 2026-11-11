# Exploration and navigation

- **Fog of war:** moving the player reveals a radius around the current stop.
  Panning, zooming and minimap clicks never reveal terrain. Bright areas are in
  sight, dim areas retain explored terrain, and dark areas are unexplored.
  Exploration persists across turns and chapters in the same city for the current
  game. A new game resets it; other cities have separate memories. There is no
  save-to-disk feature in the game yet.
- **Minimap:** north-up overview of the entire map boundary, physical extent for
  GIS-backed cities, explored percentage, camera footprint, selected travel route,
  visible threats, chapter goal and a cyan player dot. Click or drag to pan.
- **Find me:** click the minimap button or player beacon, or press **C**. An
  off-screen beacon points toward the player. The player's cyan marker pulses.
- **Places:** category badges identify playable stops: U study, H housing,
  € work, F food, B bars, T transport, A shelter and V viewpoints. Most geographic
  buildings are scenery, rather than gameplay destinations.
- **Zoom-aware markers:** overview zoom keeps the player, selected destination,
  visible threats, home, chapter goal, and explored transport/study landmarks.
  Local places and street markers appear as you zoom in. Reachable stops remain
  selectable at overview zoom, with unknown ones retaining anonymous markers.
  Marker sizes stay readable in screen pixels rather than growing over buildings.
- **Readable labels:** labels are placed by importance and avoid one another, the
  HUD, minimap, place panel, player beacon, hover tooltips and cards. Valid placements stay stable
  while panning. Crowded lower-priority labels yield; marker hover and the place
  finder still provide details. Leader lines connect displaced labels to their
  stops, and clicking a label opens that stop's inspection. Hidden local markers
  cannot accidentally intercept clicks at overview zoom.
- **Place finder:** browse explored housing, study, work, food/bar and transport
  stops by category. Results show gameplay stop distance, prioritize reachable
  destinations during movement, and have three results per page. Unknown
  reachable stops appear anonymously under All, never under purpose filters.
  Selecting a row locates and inspects the stop; it does not spend movement or
  reveal terrain. Filtering and browsing do not advance the turn. Back to places
  preserves the selected category and page; a new game resets them.
- **Inspect before travelling:** click a badge to see its purpose, available
  actions, costs, visible threats, stop count and route modes. Click **Travel here**
  to confirm. Threat warnings and travel controls come before long descriptions;
  use the mouse wheel over the panel to scroll through place details. Unknown reachable stops have question marks and reveal no names or
  threats before exploration. **Escape** closes inspection.
- **Threats:** red triangles indicate enemies; blue diamonds identify police.
  Their labels, inspection details, minimap markers and location reports disappear
  outside current sight, even when the underlying terrain has been explored.
- **Street previews:** selecting a destination paints gold ribbons onto connected
  source streets for each connection in the game's shortest stop route. The minimap
  shows the same streets in explored areas. Floating graph lines and the G toggle
  have been removed. Nearby explored buildings become translucent and recover when
  selection closes or changes; roads remain opaque. Fog still covers unknown sections.
  Disconnected or distant stops produce partial/unavailable previews, without invented
  straight connectors. Stops snap within 60 map units; stop access remains approximate.
  The cached roads lack access restrictions and service routes: previews illustrate
  road geometry, rather than verified walking or transit directions. Game connectivity,
  stop costs and movement allowance are unchanged.

Street adjacency, shortest street paths, draped highlight geometry and individual
building vertex ranges are baked offline with the city. Runtime selects cached paths
and partitions existing building geometry into opaque/translucent batches; it does
not fetch maps or regenerate building shapes.

`real_maps/game_anchors.json` now binds twelve landmarks and access/area references
through reviewed OSM identities. In addition to Gare, Hamilius, Philharmonie,
Rotondes, Neumünster and Auchan, it covers Cloche d’Or shopping centre, Stadion,
Glacis, Place de Paris, Pfaffenthal–Kirchberg interchange and Limpertsberg campus
access. The inspector distinguishes mapped sites, access points and area references
and names the source feature only after exploration. None is presented as a
surveyed building entrance. Other stops remain explicitly approximate.

The old `cloche_tram` and `pfaffenthal_lift` IDs are retained for graph compatibility,
with corrected display names: Stadion and Pfaffenthal–Kirchberg interchange. The
latter does not represent the separate panoramic lift to Ville Haute. Game
connectivity and movement costs are unchanged. See [review notes](real_maps/ANCHORS.md).

Refreshing data fails the build if a binding loses its source, becomes ambiguous,
changes source name/type, lies outside the crop, or names a missing gameplay stop.
Fictional homes and out-of-crop southern towns remain schematic; they are never
assigned to an unrelated nearby business.

Verification: release workspace tests cover exploration persistence/reset, fog
opacity, hidden actor privacy including event reports, minimap projection, verified
anchors, graph costs, and selection followed by explicit travel confirmation.

For reproducible inspection screenshots:

```sh
cargo run --release -- --seed 1867 --bot-steps 1 --inspect-stop rue_strasbourg --screenshot /tmp/place-inspector.png
```
