# Exploration and navigation

- **Playable buildings:** easy/normal/hard maps contain 50/100/150 destinations.
  Launch with `--difficulty easy|normal|hard` (default normal). Building badges show
  purpose: housing, study, work, food, bars, transport services and shelters.
  Other buildings are scenery. Explored markers sit above their actual roofs;
  selecting one outlines the footprint and marks its estimated street access.
- **New run / difficulty:** click **New game / difficulty** in the right panel or
  press **N** at any time. Choose 50, 100 or 150 buildings and click **Start new run**.
  Opening the dialog and changing the selection keep the current run intact;
  **Cancel** or **Escape** returns to it. Starting resets the run, fog, inspected
  place, finder and card selection. Gameplay shortcuts and map controls are blocked
  while the dialog is open. The current difficulty remains selected when reopening.
  Custom `--data` paths are preserved; unavailable or unbaked replacements fail
  before discarding the current game. Custom maps without difficulty variants can
  restart using their loaded settings.
- **Save/resume:** use Save or **F5** for the current GUI save slot. Resume or **F9**
  opens the run dialog; **Resume saved run** confirms replacement of the current run.
  Saves preserve RNG/decks, encounters and exams, difficulty, travel mode, fog,
  camera, inspected place, finder and card selections. New runs leave the slot intact
  until explicitly saved. There is no autosave. `--resume --save-file FILE` loads a
  chosen slot at launch; `--data` must match the saved data set. Corrupt, incompatible
  or unbaked saves are rejected before replacing the active game. See [SAVES.md](SAVES.md).
- **Resource presets:** the chooser lists starting money, grades, social and support
  payments for every option. Easy supplies larger buffers, Hard smaller ones; Normal
  inherits `config.json`. The HUD shows the support amount and interval during play.
  Movement costs, encounter targets, police rules and deadlines are unchanged.
  See [preset values and balance checks](BALANCE.md).
- **Movement:** one point covers 750 metres along the walking network, rounding
  the complete journey up once. The existing bus die and cards grant this movement
  budget. Walk + transit uses cached service connections and boarding costs, with
  no live timetable simulation. Adding destinations does not
  increase the price of passing them. The inspector shows both metres and points.
- **Transit:** choose Walk or Walk + transit before travelling. The latter combines
  streets, platforms and directional cached bus/tram services, falling back to walking
  when that costs less. Ride legs are cyan; walking legs are gold. The inspector shows
  boardings and service legs without naming unexplored stops. Changing mode does not
  advance the turn. See [source and game-cost rules](real_maps/TRANSIT.md).
- **What next?:** after rolling movement, up to two suggestions highlight known,
  reachable opportunities for chapter goals or urgent money, grades and social needs.
  They describe the action, entry/success costs and whether an encounter must be won.
  Visible threats carry warnings; hidden actors do not change recommendations.
  If no useful known action is reachable, an anonymous unexplored building may be
  suggested. A completed chapter can point to its public goal without revealing an
  unexplored building's identity. Preview opens inspection; movement still requires
  **Travel here**. Suggestions do not roll dice, explore terrain or advance the turn.
- **Street previews:** select a destination to paint its direct street route gold.
  No schematic intermediate stops are required. Nearby explored buildings become
  translucent and restore when the route changes or closes. The minimap shows the
  same route in explored areas. Roads remain opaque; unknown sections remain fogged.
- **Fog of war:** moving reveals the area around the player. Bright areas are in
  sight, dim areas are remembered, and dark areas are unexplored. Camera movement,
  minimap clicks and inspection do not explore. Memory persists through chapters
  in the same city for the current run; new games reset it.
- **Minimap:** north-up overview with physical extent, explored percentage, camera
  footprint, selected route, visible threats, goal and cyan player dot. Click or
  drag to pan. Click Find me, the player beacon, or press **C** to return.
- **3D markers:** the player is a cyan board-game pawn, enemies are red pointed
  pawns, police have blue faceted heads, and the politician wears an amber/black
  hat. Your home is a house token and the chapter goal a flag. Destinations use
  raised transit-style totems with high-contrast signs: ⌂ housing, U study, € work,
  F food, B bars and T transport. Unknown destinations show only a neutral question
  mark. The finder includes the sign key. Gold bases identify the selection or
  reachable stops; a solid torus pulses around the player. Player and enemy pieces
  are separated when they share a building. Encounters frame them below the action
  panel. Meshes, sign textures and materials
  are cached and reused.
- **Picking:** click the raised cap, post, pawn or its label to inspect. Hover and
  clicks use the full projected marker volume at every zoom/perspective, with a
  minimum 44 × 44 pixel target. Inspection still requires Travel here to move.
- **Markers and labels:** zoom hides local detail while preserving important
  destinations. Labels avoid each other and the HUD; leader lines attach displaced
  labels to their building markers. Hidden detail cannot intercept clicks.
- **Place finder:** filter explored places by purpose. Unknown reachable places
  appear anonymously under All. Results prioritize reachability, then movement cost.
  Selecting a place locates and inspects it without moving or revealing terrain.
- **Inspect before travelling:** the inspector labels your current place separately
  from destination previews. Guidance follows the current phase: roll first, finish
  an encounter, choose a chapter reward, or finish this turn. Disconnected places
  explicitly report no route. Confirming Travel here ends movement; selecting a
  preview does not. The node-action panel calls the skip action **End turn**.
  Check purpose, costs, visible threats and distance,
  then choose **Travel here**. Threats and controls precede longer descriptions.
  Scroll the inspector for details; **Escape** closes it and restores buildings.
- **Threats:** the city uses red enemy pawns and blue police pawns; the minimap
  keeps compact red triangles and blue diamonds. Actor details and markers
  disappear outside current sight, even in remembered areas.
- **Location precision:** each destination has a real OSM footprint. Game uses of
  buildings are identified as fictional where appropriate; access may be estimated
  rather than a mapped entrance. Walking routes exclude railways and restricted
  source roads. Transit uses static OSM route relations, not live departures.

See [playable-map data and rebuild instructions](real_maps/PLAYABLE.md).
Reviewed landmark identities remain in [ANCHORS.md](real_maps/ANCHORS.md), but building
coordinates now determine markers and access rather than overriding them with area
or transport-label positions.

```sh
RUSTC_WRAPPER= cargo run --release --offline -- --difficulty normal --seed 1867 \
  --bot-steps 1 --inspect-stop place_paris --zoom 0.45 \
  --screenshot target/ux-review/building-place-paris.png
```

Reproducible player scenarios and the unfilled human-results form are documented in
[PLAYTEST.md](PLAYTEST.md). Prepared fixtures are not completed human sessions.

The GUI now opens with four sequential, **fictional** nationality runs and a short
arrival dialogue. Graduation unlocks the next perspective. Map size is a separate
choice. Dice and hand changes are animated. See [campaign rules and content](CAMPAIGN.md).

Map redraws now retain unchanged destination groups, with marker scale applied
before the first rendered frame. Wheel zoom and camera transitions ease smoothly.
Map, dice and card features live in separate Bevy plugins; selected cards and pile
controls have their own render root. See [UI.md](UI.md) for ownership and pile rules.

The right panel now shows your current place and the active Roll / Travel / Act
stage. Latest events are scrollable with the newest result first. Reading a hand
card preserves this panel and its scroll position. Campaigns introduce later
chapters, the first encounter and the defence with short saved story moments;
acknowledged moments do not repeat after loading. Intro replays the arrival only.
