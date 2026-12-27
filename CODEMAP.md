# Code map

Where everything lives in Hostile Takeover. Design is in `PLAN.md`; this file
is about the code. Keep it up to date when you add or move modules.

**Build, run and test with `--release` only** (debug Bevy builds are not
supported):

```
cargo run --release                      # the game window
cargo run --release -- --text            # in the terminal (same binary)
cargo run --release --bin hostile_takeover_text -- --auto --seed 5   # bot, no Bevy
cargo run --release --bin hostile_takeover_routes                      # authored routes, window
cargo run --release --no-default-features --bin hostile_takeover_routes  # authored routes, terminal
cargo test --release --workspace         # data checks, 600 bot games, terrain
cargo clippy --release --workspace --all-targets
cargo run --release -p ht_gui --example map_viewer -- --season winter  # map only: 1-4/Tab seasons, O/H, F12
cargo run --release -p ht_core --example sim -- 1000 smart     # balance statistics
cargo run --release -p ht_core --example sim -- 1 smart trace  # one game's full log
python3 tools/gen_luxembourg.py          # regenerate the city graph JSON
```

## Shared map crates

Cargo resolves `tmz_map`, `tmz_terrain` and `tmz_map_view` from crates.io. This
workspace aliases them as `ht_map`, `ht_terrain` and `ht_map_view` respectively.
The city data stays in this game.

## Crates

```
hostile_takeover (root: three thin binaries)
├── ht_gui        Bevy front-end
│   ├── ht_battle_view battle artwork, dialogs and controls (Bevy)
│   ├── ht_cards_view card layout and motion (Bevy)
│   ├── ht_map_view   3D city map (Bevy)
│   ├── ht_dice_view  3D dice for Bevy          ┐ reusable: know nothing
│   └── ht_terrain    terrain generator (no Bevy)│ about this game
│       └── ht_map    city graph (no Bevy)       │
├── ht_text       terminal front-end (no Bevy)   │
├── ht_routes     authored routes and terminal  │
└── ht_core       rules (no Bevy)                │
    ├── ht_cards  generic draw/discard piles (no Bevy)
    ├── ht_battle fight mechanics (no Bevy)      │
    ├── ht_dice   RNG + d20 check (no Bevy)      │
    └── ht_map                                   ┘
```

`ht_cards`, `ht_cards_view`, `ht_battle_view`, `ht_dice`, `ht_dice_view`,
`ht_map`, `ht_map_view` and `ht_battle` are game-agnostic: they never depend
on `ht_core`, so other games can use them. `ht_terrain` needs only `ht_map`
at runtime; the host selects anchor registries and supplies routing endpoint
overrides. Its tests and preview example still depend on `ht_core` and game fixtures. Only the GUI and presentation crates depend on Bevy, so the rules, the terrain and their tests
build quickly and in parallel. Workspace dependencies are declared once in
the root `Cargo.toml` (`[workspace.dependencies]`).

| Path | What |
|---|---|
| `src/main.rs` | `hostile_takeover`: parse args → load data → `ht_gui::run` (or `ht_text::run` with `--text`). Needs the `gui` feature (default). |
| `src/bin/hostile_takeover_text.rs` | `hostile_takeover_text`: terminal only, builds without Bevy (`--no-default-features`). |
| `src/bin/hostile_takeover_routes.rs` | `hostile_takeover_routes`: opens the route window by default, accepts `--seed NUMBER` and `--text`. |
| `crates/ht_routes` | Four authored routes in `places.rs`, housing and seasonal turns in `run.rs`, combat adapter in `battle.rs`, and the terminal driver in `terminal.rs`. Reuses country profiles and combat content from `ht_core`. |
| `crates/ht_gui/src/routes/` | Graphical route front end. Shows eligible stops from the authored routes on the baked Luxembourg map. Travel reveals the map and minimap along the street path. Reuses battle stages, card faces, and dice views. |
| `crates/ht_cards` | Generic shuffled draw/discard piles, independent of card definitions. |
| `crates/ht_cards_view` | Bevy card-face layout and card animation. |
| `crates/ht_battle_view` | Bevy battle stages, retained dialogs, scrolling, controls and action messages. |
| `crates/ht_core` | The rules. Plain Rust + serde. |
| `crates/ht_battle` | Symmetric discourse combat: composure, defense, combo effects, forecasts and action budgets. Plain Rust + serde. |
| `crates/ht_dice` | `Rng` (SplitMix64) and the d20 check rule. Plain Rust + serde. |
| `crates/ht_dice_view` | Bevy 3D dice: meshes, numeral atlas, off-screen scene, roll clock. |
| `tmz_map` | City graph: nodes, edges, districts, street navigation, transit. Plain Rust + serde. |
| `tmz_terrain` | Procedural SimCity-style terrain under an `ht_map::Map` (offline input). |
| `crates/ht_text` | Terminal UI over `ht_core::Game`. |
| `tmz_map_view` | Bevy 3D city map drawn from what the host describes: camera, baked city, fog, pieces, labels, weather. |
| `crates/ht_gui` | Bevy UI over `ht_core::Game`; describes the game to the view crates. `examples/map_viewer.rs`: the baked city alone (no fog, pieces or rules) to judge lighting and ground; switch seasons, toggle shadows/occlusion, shows fps and frame time (`--uncapped` turns vsync off to measure frame cost), `--screenshot` waits for shaders. `frame_pacing.rs`: uses `ht_map_view::pacing` (20 fps idle, 4 unfocused) and keeps full rate during dice, battle feedback and departing cards; 4 worker threads. The viewer paces the same way unless `--uncapped`. |
| `assets/data/` | All game content (JSON). See "Data files". |
| `assets/locales/<locale>/` | Every player-facing string, as Fluent (`.ftl`). See "Text and translations". |
| `LICENSE`, `THIRD_PARTY.md` | MIT for the game; the map data, font and papers that keep their own terms. |
| `assets/fonts/` | DejaVu Sans (free licence included): Bevy's built-in font lacks `€`, `“”`, `★`... |
| `tools/make_pawns.py` | Cuts `assets/battle/characters` out as map standees with a cream edge (`assets/ui/pawns`). Run it after changing a character. |
| `tools/make_looks.py` | Turns drawings of the student (`art/student`, in key colours) into looks the game recolours (`assets/battle/looks`). `GARMENTS.md` and `FEMININE.md` have the prompts for the drawings. |
| `tools/make_rarity.py` | Draws the fiscal stamp and the notary's seal (`assets/ui/rarity`). |
| `tools/make_badges.py` | Draws the place badges and store tags (`assets/ui/places`): smooth pins with the icons drawn after `ICONS.md` (`art/places`), or a block icon until there is one. A new node type needs a badge here and in `pawns.rs`. |
| `tools/gen_luxembourg.py` | Generates `assets/data/cities/luxembourg.json` (nodes, edges, districts, rivers, forests) from real coordinates. Deterministic. |

## `ht_core` — the rules

`lib.rs` re-exports `Game`, `Phase`, `GameData`.

### `data/` — JSON content and validation

| File | Contents |
|---|---|
| `mod.rs` | Module list + re-exports. |
| `effect.rs` | `Effect` (the one change-the-world format: `{"type": "money", "amount": -50}`), `Outcome`, `Memory`. |
| `cards.rs` | `Card`/`CardKind` (student), `EnemyCard` (intents), `Enemy`, `SystemCard`/`SystemKind`, `Law`. |
| `world.rs` | `Season`, `NodeType`/`NodeAction`, `Objective`, `Map` (one chapter: start, exit, police, objectives, enemies; derefs to its `ht_map::Map` graph). Re-exports `ht_map`. |
| `rarity.rs` | `Rarity`, `Rarities` (`rarities.json`), `deal_by_rarity`: which cards rewards and stocks offer. |
| `stores.rs` | `Stores`, `StoreKind` (`stores.json`). |
| `boss.rs` | `Bosses`, `Boss`, `SecondPhase` (`bosses.json`): who guards each exit, and what each difficulty changes. |
| `injury.rs` | `Injuries`, `Wounds` (`injuries.json`): what a defeat costs in health, and where it is treated. |
| `pair.rs` | `Pairs`, `Pair`, `PairLevel` (`pairs.json`): who works together, the helper's trick, their health and how often they meet the student. |
| `garment.rs` | `Garments`, `Garment`, `Impression` (`garments.json`): who is impressed by which clothes, prices and shops. |
| `street.rs` | `Street` (`street.json`): who gets in the way on arrival, how often, and what beating them brings. |
| `config.rs` | `Config` (balance numbers), `HousingTier`, `FinalExamConfig`, `Ending`/`EndingCause`. |
| `load.rs` | `GameData` (all content, `BTreeMap`s for determinism), `GameData::load(dir)` (reads every file, then validates; returns *all* errors). |
| `validate.rs` | Cross-file checks: every id points at something real, ranges, reachability. |

### `game/` — the state machine

Front-ends look at `game.phase`, call one action, then `drain_log()`.
Every action returns `Err(reason)` if not allowed and ends with `settle()`
(turns a pending game-over into `Phase::GameOver`).

| File | Contents |
|---|---|
| `mod.rs` | `struct Game` (all state), `Game::new`, small helpers: `say` (log), `set_end`, `settle`, `remember` (memories for the exam), `draw_card`, `add_card`, `discard_from_hand`, `find_home`, `load_map`. |
| `types.rs` | `Phase` (Bus → Move → Node / Encounter / Draft / FinalExam / GameOver), `Student`, `Pile` (re-exported from `ht_cards`, draw + discard), `Encounter`, `Context`, `Source`, `Exam`, `NodeOption`, `ActiveLaw`, `ActionResult`. |
| `query.rs` | Read-only: `map`, `season`, `destinations`, `node_options`, `objective_met/text`, `status`, `card_label`... |
| `actions.rs` | Player actions outside fights: `play_card` (bus phase), `roll_bus`, `travel`, `choose_option`, `choose_draft`. |
| `store.rs` | Stores: deterministic stock, `store_buy`, `store_remove`, `store_leave`, prices and refusals. |
| `encounter.rs` | `encounter_roll` (optional opening D4), `encounter_play`, `encounter_pass` (visible enemy response), deck refill, `encounter_flee`, rewards. |
| `look.rs` | `Look`: body, sex, skin, hair and clothes by id, saved with the run. Only the garment has rules. |
| `garment.rs` | `first_impression` (shield at the start of a fight), `garments_at` (what a shop sells), changing clothes. |
| `exam.rs` | Final Exam: `start_exam`, `next_question` (1 real memory + 2 decoys), `exam_answer`. |
| `pair.rs` | Two enemies at once: `Table` (the second one's cards), `encounter_aim`, `street_pair`, and what happens when one of them falls. |
| `effects.rs` | `apply_effect(s)` (every `Effect` variant), `evict` (housing tier down; street → Broke). |
| `turn.rs` | Round flow: `start_round` (upkeep: draw, rent, season, depression, deadline), `arrive` (laws, police, node enemies), `system_turn` (event card, politician + law, police chase). |

### Others

| File | Contents |
|---|---|
| `bot/mod.rs` | `Bot`, `play_out` (whole game with a bot). |
| `bot/random.rs` | `bot::step`: random legal moves (smoke tests, `--auto`). |
| `bot/smart.rs` | `bot::smart_step`: goal-directed play: walks to what it needs, scores node options, remembers 75% of exam answers. Used by balance tests, the `sim` example, `--bot-steps`. |
| `bot/shop.rs` | When the smart bot trades cards, and `strength`: what a card is worth (from `battle_balance --cards`), also used for drafts. |
| `bot/needs.rs` | `Needs`: how much money / social / grades / ECTS / housing matter right now; values effects. |
| `bot/fight.rs` | Discourse card choice: attack, useful defense, growth and temporary boosts under the action budget. |
| `examples/sim.rs` | Plays N games with a bot: endings, chapter reached, fights won/lost per enemy, battles per chapter in full runs, boss fights won per chapter, `trace` prints a full log. `--no-stores`, `--no-clothes`, `--wear=ID` (start in those clothes) and `--data=DIR` compare rules. |
| `message.rs` | `Message` (a Fluent id + typed args + fallback, or raw text; serialisable, so logs and saves stay translatable), `msg`, `content`, `signed`, `text_list`. `english()` formats from the embedded en-US catalog for the terminal, bots and tests. |
| `assets.rs` | `find_assets` (cwd / next to exe / manifest dir), `time_seed`. |
| `cli.rs` | `Args::parse()` and `USAGE`, `Args::load_data` (prints all data errors and exits). |
| `tests/smoke.rs` | Data is valid; same seed = same game; 500 random games finish; broken data is reported; "rich" smart bots reach the exam; **balance guard**: the smart bot graduates between 1% and 50% and finds a room > 80%. |

## `ht_battle` — fight mechanics

Both sides use the same seven card effects in `Fight::play`. The player starts
with three actions and can risk a D4 before the first play. The enemy rolls
each round. `Fight::forecast` simulates the plan on a copy, including shield
spending, weakness and multi-hit attacks. The host owns decks, hands, enemy
plans and rewards. The serialized `resolve` and `patience` fields hold enemy
and player composure. `pair.rs` adds a second opponent: `Fight::aim` swaps the
one being aimed at with the `Partner` who waits, and `Trick` is what the partner
does for the other. See [the card guide](CARDS.md) for examples and
[the battle assets guide](assets/battle/README.md) for data fields.

## `ht_dice` — randomness and checks

| File | Contents |
|---|---|
| `rng.rs` | `Rng` (SplitMix64): `die`, `below`, `chance`, `shuffle`, `pick`. Own RNG so seeds never change. `ht_core::rng::Rng` re-exports it. |
| `d20.rs` | `succeeds` (natural 20 wins, natural 1 fails) and `success_chance`. |

## `ht_dice_view` — 3D dice for Bevy

The host rolls (rules) and only shows the result here: `DiceViewPlugin`,
then `DiceRoller::start(sides, value)` / `skip()` / `revealed()` / `busy()`,
and `DiceScene::image` in any `ImageNode`.

| File | Contents |
|---|---|
| `lib.rs` | `DiceViewPlugin` (render layer option), `DiceViewSystems` set. |
| `mesh.rs` | Bevelled d4/d6/d8/d12/d20 meshes, face frames, result rims, `result_rotation`. |
| `labels.rs` | Numeral atlas rasterised from the bundled font. |
| `scene.rs` | Off-screen lit scene + camera rendering to an image, `DiceRoller` clock, tumble animation. |

## `ht_map` — the city graph

`lib.rs`: `MapNode`, `BuildingSite`, `District`, `River`, `Area`,
`Edge`/`EdgeKind`, `City` (file format), `CityNavigation` (street distances,
routes, `TransitNetwork`), `TravelMode`, and `Map` (`From<City>`, `build`
puts a base city under it, `node`, `neighbours`, `hops` BFS, `distances`,
`transit_journey`).

## `ht_terrain` — the city around the graph

| File | Contents |
|---|---|
| `lib.rs` | Re-exports `generate`, `Terrain`, `Cell`, `Style`, `Shade`, `Season`. |
| `water.rs` | Build-time coastline triangulation, island holes and elevation fitting. |
| `cell.rs` | `Cell` (one texel: water, road, roof, field...), `Style` (old town, urban, towers, suburb, village, campus, ruin), `Shade`. |
| `generate.rs` | `generate(map, seed) -> Terrain`. Layers: rivers → roads (graph edges rasterised) → parks → city blocks (density from nearby nodes, style from district, grid rotated per district) → wooded valleys → suburbs → fields/forests. `TEXEL` = map units per texel. |
| `lots.rs` | How a city block is filled per style: perimeter blocks with courtyards, old-town rows, towers on plazas, houses with gardens. |
| `render.rs` | `Terrain::render(season) -> RGBA`: palettes per season (snow, autumn leaves, blossom), roof shading. `Surface` (grass, trees, field, paved, soil) and `Terrain::render_surface`, baked as a per-texel layer for ground detail shading. |
| `noise.rs`, `geom.rs` | Hashing, value noise / fbm; segment distance, point grid. |
| `examples/preview.rs` | Writes the terrain as PPM images per season. |

## `ht_gui` — Bevy front-end

`lib.rs` has layout constants (`TOP`, `RIGHT`, `CARD_W/H`, zoom limits),
`GuiOptions`, `run` (plugins + system order) and `mod prelude` (Bevy +
`ht_core` + every module's items; each module starts with
`use crate::prelude::*;`). Items are `pub(crate)`.

Systems run chained each frame, in this order:
`handle_clicks → handle_keys → handle_map_mouse → handle_hover →
camera_control → update_terrain → rebuild_map → rebuild_ui →
street_label_visibility → update_tooltip → draw_map_edges → draw_weather`.

| File | Contents |
|---|---|
| `state.rs` | `UiState` (resource: the `Game`, log, picked card, selected modifiers, dirty flags), `UiAction` (every clickable thing), `dispatch` (action → `Game` call → mark dirty), card pick/play logic; components `UiRoot`, `Tooltip`, `Hoverable`, `FanCard`. |
| `setup.rs` | Camera, fonts (`Fonts`), circle mesh (`MapAssets`), the hover tooltip entity. |
| `input.rs` | UI presses (`PointerPress` messages → `UiAction`), keyboard shortcuts, map mouse (wheel zoom, drag pan, click to travel), hover effects (button colour, card lift). |
| `map_plugin.rs` | `CityMapPlugin`: adds `ht_map_view::MapViewPlugin` and schedules the describing systems below around `MapViewSystems`. |
| `camera.rs` | `camera_control`: tells `CameraControl` what to look at (student, found place, journey; `frame` fits the student and a chosen stop into `clear_area`, the part no panel covers), the bounds, heights and whether panning is allowed. |
| `terrain_view.rs` | `update_terrain` picks the baked city + season for `CityView`; `TerrainCache` (this game's anchors, building sites, a mirror of the loaded city), `moonlight` (the crate's night, brighter), `travel_groups`, street preview and route notice. |
| `travel_animation.rs` | `update_travel_motion`: starts `TravelMotion` along the cached street path when the student moves. |
| `opening.rs` | The first turn of a new game: `opening` derives the stage (Station, City, Rooms, Viewing) from the game, `OpeningCamera` flies the camera, `wanted_stops` are the gold rings. The HUD, hand, die and map ask it what to hide. |
| `mipmaps.rs` | Smaller copies of the badges and pieces (`ui/places`, `ui/pawns`), so their outlines stay whole at map size. |
| `pawns.rs`, `standee.wesl`, `ground_pulse.wesl` | `PawnPlugin`: swaps the plain pawns and signs of `ht_map_view` for standees of the battle cast (`assets/ui/pawns`) and place badges (`assets/ui/places`), rings the stops in reach and dims the others while moving, and draws the target and arrow at the chosen stop. `pick_place` makes the whole piece clickable. |
| `route_arcs.rs` | `describe_route_overlay`: which route, building outline and boarding stops to highlight. |
| `route_ribbon.rs`, `route_ribbon.wesl` | `RouteRibbon`: the chosen route as an inked ribbon with marching chevrons. Unrolls when shown, rolls up behind the walking pawn, hidden over unexplored ground. |
| `exploration.rs` | `update_exploration` (reveal around the student), `fog_message` (hide narration about places out of sight). |
| `markers.rs` | `place_symbol`: which sign a place kind gets. Which piece stands for an enemy, the police or the politician is decided in `map_view.rs::rebuild_map`. |
| `dice_plugin.rs`, `dice_presentation.rs` | `DicePlugin`: the localized roll dialog around `ht_dice_view`; `Presentation` tracks which rules roll was already shown. |
| `battle_feedback.rs` | Converts exact transient core exchange deltas into result banners and character impacts, synchronized with dice reveal. |
| `battle_view.rs` | Host adapter: battle artwork and translated dialog data; validates action revisions and dispatches game actions. |
| `battle_pair.rs` | Two enemies on the stage: `Cast` (front, behind, place) and what the screen says about the one behind. |
| `student_look.rs` | `StudentPlugin`: `Wardrobe` (looks with pictures, colours from `looks.json`), `StudentArt` (battle poses and map piece painted in the chosen colours), `StudentPiece` / `StudentPortrait` pictures, the last look kept in `student-look.json`. |
| `student_page.rs` | "Who are you?", the first page of a new game. |
| `map_view.rs` | `rebuild_map` describes every place into `MapScene` (role, piece, colours, labels), `decorate_map_labels` (click + translation), `describe_label_obstacles`, destination outline. |
| `place_tooltip.rs` | `describe_place` (what a stop offers, who is in sight there, what the walk costs; nothing but that under fog) and `update_tooltip`, which draws it beside the pointer, never over a fight still playing out or the chosen stop. `--hover-stop ID` shows it for screenshots. |
| `edge_markers.rs` | Tokens at the screen edge pointing to the student, or to the exit once the chapter goal is met, while off screen. Clicking one moves the camera there. |
| `map_options.rs` | `MapOptions` (fog of war on/off, off by default, kept in `map-options.json`), the menu switch, `in_sight`. The rules never use fog. `--fog` forces it for a session. |
| `cards.rs` | Playing cards: `card_face` (corner indices, suits, outcomes), `CardView::Upgrade` (study), `hand_fan` (arc, overlap, hover/pick transforms, play hint). |
| `card_gallery.rs` | The fan of full-size cards and its keys, shared by the pile browser, chapter rewards and Routes study. Hosts supply actions and card contents. |
| `store_view.rs` | Bookshop and recycling screens: `Focus` moves the preview, `StoreAction::Deal` pays. |
| `reward.rs` | Chapter rewards: `Focus` moves the preview, only `RewardAction::Keep` takes the card. |
| `panels.rs` | `rebuild_ui`, `hud` (status chips: `stats`, rent only when close; the goal ticket: `next_goal`, `goal_place`), `side_panel` (menu: save, checklist, map filters, fog, log). Hidden during fights and the exam. |
| `overlay.rs` | Shows the card draft over the map. Fight dialogs live in `ht_battle_view`. |
| `exam_view.rs` | The Final Exam on the battle stage. `ExamView` keeps the last question and the old score on show until the die has landed, then says how the answer went. |
| `ending_view.rs` | The last page of a run; endings at the defence keep the Jury on stage (`before_the_jury`). |
| `widgets.rs` | `text`, `bold`, `button` (take `impl Into<UiText>` and attach `TranslatedText`), `effects_text`, `pips`. |
| `localization.rs` | `GameLocalizationPlugin` (bevy_fluent: loads `assets/locales`, builds the `Localization` catalog, `translate_text` fills every `Text` that has a `TranslatedText`), `UiText` (= `ht_core::message::Message`), `ResolveText`, helpers `place_name`, `country_text`, `node_option_text`, `memory_text`. Locale from `HOSTILE_TAKEOVER_LOCALE` (default and fallback `en-US`). |
| `palette.rs` | Season palettes, node/edge colours, UI colour constants. |
| `weather.rs` | `describe_weather`: the season's `WeatherStyle` and screen margins. |
| `dev.rs` | `--screenshot`: save one frame and quit. `--travel-to ID`: play one walk without moving the game (with `--screenshot`, caught mid-walk). |

## `ht_text` — terminal front-end

`lib.rs` (`run`: play or `--auto`, print the ending), `play.rs` (input loop
per phase), `view.rs` (hand, map, help printing).

## Text and translations

The rules never build English sentences: they log and return `Message`s
(`msg("core-...").arg("amount", 3)`). The GUI resolves them through
bevy_fluent each time the catalog or the text changes; `ht_text` and the
bots call `.english()`.

See [LOCALIZATION.md](LOCALIZATION.md) for adding a language, fallback behaviour and validation.
`ht_core/examples/check_locales.rs` validates locale bundles without Bevy; run it
with `cargo run --release -p ht_core --example check_locales --offline -- assets/locales`.

| File | What |
|---|---|
| `assets/locales/en-US/main.ftl.ron` | The bundle: locale + list of `.ftl` resources. A new language is a sibling folder with the same files. |
| `ui.ftl` | GUI labels, hints and map text (`ui-*`, `map-*`, `effect-*`...). |
| `core.ftl` | Messages produced by `ht_core` (log lines, action errors: `core-*`). |
| `dialogue.ftl` | Story beats (arrival, chapter and encounter moments). |

Content authored in `assets/data` (cards, enemies, laws, places...) is not
copied into en-US: `message::content(kind, id, field, text)` shows the JSON
text unless a locale defines `<kind>-<id>-<field>` (underscores in ids become
dashes, e.g. `card-polite-excuse-name`, `place-<node id>-name`). A translation
adds a `content.ftl` with those keys to its own bundle.

Catalog ids are always written with `msg("id")`; plain strings are plain text.
Log messages are one line each (the GUI colours and collapses per entry).

Do not use Fluent functions (`NUMBER()`, `DATETIME()`): bevy_fluent's bundles
register none. Round numbers in code instead. A test in `message.rs` checks this.

## Data files (`assets/data/`)

See [CARDS.md](CARDS.md) for the student/intent catalog, reward sources and expansion notes.

| File | What |
|---|---|
| `config.json` | Balance numbers (`[tune]` in the plan), housing tiers, starting deck, map order, Final Exam. |
| `cards.json` | Student cards. |
| `enemy_cards.json` / `enemies.json` | Enemy combat cards / enemies (composure, deck, rewards, memory). |
| `system_cards.json` | The System's events and roll spoilers. |
| `laws.json` | What the Politician can pass. |
| `node_types.json` | Actions available at each kind of node. An action can set `rotates_with` to the zero-based index of a base action. The base goes first, then its alternates in file order, one per campaign round. |
| `seasons.json` | Calendar rules and weather texts. |
| `battle_seasons.json` | Chapter combat rules, enemy reinforcements, opening perks and featured course drafts. |
| `rarities.json` | Optional: odds and bookshop price of photocopies, stamped and notarised cards. |
| `stores.json` | Optional: where cards are bought and removed, prices, and the debt instalment. |
| `bosses.json` | Optional: the boss of each chapter, its second phase and prize, and health per difficulty. |
| `injuries.json` | Optional: health lost per defeat and difficulty, healing at home, hospitals and their price. |
| `pairs.json` | Optional: enemies who fight together, the helper's trick, health in percent and chance per chapter and difficulty. |
| `garments.json` | Optional: clothes, their price and shops, who is impressed or put off, and how much shield that is worth per difficulty. |
| `street.json` | Optional: chance of a fight on arrival per chapter, and who picks it at each kind of place. |
| `endings.json` | Ending jokes per cause. |
| `system_cards.json` `seasons` | Optional list of season ids an event can happen in (Snow Chaos only in winter...). |
| `cities/luxembourg.json` | **Generated** by `tools/gen_luxembourg.py`: 282 nodes, edges, districts (+ style), rivers, forests/parks. |
| `maps/*.json` | One per chapter: which city, goal, start/exit, starting enemies. |

## How one round flows

```
Phase::Bus        play_card / roll_bus            (actions.rs)
Phase::Move       travel → arrive                 (actions.rs → turn.rs)
                  law on_enter; police / enemy?   → start_encounter (encounter.rs)
Phase::Node       choose_option                   (actions.rs)
                  effects / encounter / rest / exit (→ Draft → next map or exam)
                  → system_turn                   (turn.rs: event, politician, police)
                  → start_round                   (turn.rs: upkeep) → Phase::Bus
Phase::Encounter  encounter_play / pass / flee    (encounter.rs) → back to the flow above
```

## Where do I change...?

| I want to... | Go to |
|---|---|
| Add a card, enemy, event, law, ending | The JSON in `assets/data/` (validated on load). |
| Change a number (rent, hand size, police speed...) | `assets/data/config.json`. |
| Add a new kind of effect | `data/effect.rs` (variant) → `game/effects.rs` (apply) → `data/validate.rs` (check ids) → `ht_gui/widgets.rs::effects_text`. |
| Change how fights work | `ht_core/src/game/encounter.rs` (cards, effects, flow); `ht_battle` (composure, shield, growth, temporary power, combos and the opening gamble). |
| Check the balance after changing data | `cargo run --release -p ht_core --example sim -- 2000`, then `cargo test --release --workspace` (balance guard). |
| Change the city layout | `tools/gen_luxembourg.py` (districts, links, rivers, forests), then run it. |
| Change how the map is drawn (pieces, labels, camera, fog) | `ht_map_view`. What is shown for this game: `ht_gui/src/map_view.rs::rebuild_map`. |
| Change how the city *looks* | `ht_terrain/src/lots.rs` (buildings), `generate.rs` (layers), `render.rs` (colours), `ht_map_view/src/terrain.wesl` (ground detail), `lighting.rs` (sun). |
| Change the card look or fan | `ht_gui/src/cards.rs` (+ sizes in `lib.rs`). |
| Add a button / panel | `UiAction` in `state.rs` (+ `dispatch`), draw it in `panels.rs` or `overlay.rs`. |
| Add a GUI system | Write it in the right module, add it to the chain in `ht_gui/src/lib.rs::run`. |

## Conventions

- `--release` for everything.
- Determinism: `BTreeMap`/`BTreeSet` (never `HashMap` in rules), own `Rng`,
  terrain seeded by a constant: same seed, same game, same city.
- `ht_core` and `ht_terrain` never depend on Bevy.
- JSON uses stable `snake_case` ids; `deny_unknown_fields` catches typos.
- Internal methods split across `game/*.rs` are `pub(crate)`.
- Files stay small and focused: split a module when it passes ~1000 lines.

Reusable dice rendering bundles its font and license in `crates/ht_dice_view/assets`.
Terrain routing never embeds game anchors: `ht_gui/build.rs` supplies reviewed
positions through `bake_city_with_positions`; the default bake uses node positions.

## `ht_map_view` — the 3D city map

Add `MapViewPlugin`; every frame the host fills resources and the crate draws.
Order host systems around `MapViewSystems` (`LoadCity → Pointer → GlideZoom →
DriveCamera → Fog → Scene`, plus `Overlays`, and `Markers` / `Labels` in
`PostUpdate`).

| File | Host fills | Crate does |
|---|---|---|
| `city.rs` | `CityView::source` (`CitySource`: key, baked bytes, season) | Uploads ground, water and building meshes; exposes streets, bounds, places, minimap. Only buildings cast shadows (ground, water and roads do not: redrawing the dense ground into every cascade cost ~7 ms a frame). |
| `camera.rs` | `CameraControl` target, bounds, heights, `active` | `glide_zoom`, `drive_camera` (keys, pan, glide, clamp, tilt), `size_markers`. `CityCamera`. |
| `exploration.rs` | `Exploration::reveal(seed, city, bounds, position)` | Sight and memory grid, fog plane, `ExplorationSave`. |
| `scene.rs` | `MapScene` (`ScenePlace`: position, `MapRole`, `MarkerPiece`, colours, `SceneLabel`s), `LabelObstacles` | Retained entity per place (respawned only when its description changes), label projection. |
| `travel.rs` | `TravelMotion::start(path)` / `place` / `tick` | Hopping piece along the path, `order_travel_path`. |
| `route_overlay.rs` | `RouteOverlay` (`set_route`, outlines, pins) | Dots flowing along the route over explored ground, footprint outlines, pins. |
| `minimap.rs` | Marks on a `MinimapImage` (`dot`, `cross`, `segments`, `view_footprint`) | Overview of the explored ground, `MiniProjection`. |
| `pointer.rs` | `MapPointer::enabled`, `over_ui` | Wheel zoom, drag pan, `MapPointer::clicked`; `MapScene::pick` finds the piece under the cursor. |
| `weather.rs` | `Weather::style`, `top`, `right` | Falling particles over explored ground. |
| `pacing.rs` | Insert `pacing::reactive(idle_fps, unfocused_fps)` as `WinitSettings`; send `RequestRedraw` for host animations | `keep_map_awake`: full-rate frames for 1.5 s after input and while the camera glides or a piece travels; otherwise the idle tick. |
| `lighting.rs` | `MapLighting` (sun elevation/azimuth/colour, sky light, shadows, ambient occlusion; `MapLighting::season` presets) | Points the `MapSun`, sets the global ambient light, fits shadow cascades and the SSAO radius to the zoom. The camera uses SMAA because SSAO needs MSAA off; SSAO shaders compile a few seconds after start-up, so frame-90 `--screenshot`s miss it. Pieces and the fog plane cast no shadows. |
| `building_fade.rs` | `clear_buildings_along(segments)` | Fades buildings beside a route; `city_mesh`. Settled batches are skipped until their mask changes. |
| `layout.rs`, `markers.rs`, `marker_icons.rs`, `marker_mesh.rs` | `MarkerSymbols` (optional, before startup) | `MapRole` zoom policy, `place_labels`, 3D pieces named by shape (`Player`, `SpikedPawn`, `DiamondPawn`, `HattedPawn`, `Flag`, `House`, `Sign`) and sign faces. |
| `water.rs`, `water.wesl` | — | Animated water material (shader embedded in the crate). |
| `terrain.rs`, `terrain.wesl` | — | Ground material: the baked colours plus procedural, world-tiled detail per `Surface` (grass patches, tree crowns, soil grit), blended across the four nearest texels; octaves fade with pixel footprint to avoid shimmer. Winter calms the grass. |
| `bounds.rs` | — | `MapBounds`, `world()` (JSON y-down → world y-up). |

Still in `ht_gui` because they are this game's UI: edge markers and guidance
(`edge_markers.rs`, `navigation.rs`), place filters (`places.rs`), the radial menu and the tooltip. `route_arcs.rs` chooses what `RouteOverlay` highlights.

## Reusable cards and battle presentation

- `ht_cards::Pile<T>` owns shuffled draw/discard mechanics, using `ht_dice::Rng`.
  `ht_core::game::Pile` re-exports it with string IDs by default. Card definitions,
  effects, hands and play legality remain game rules in `ht_core`.
- `ht_cards_view::card_face` builds mirrored corner indices and the content column;
  callbacks let the host provide localized text and content bundles. `FanLayout`
  computes hand geometry from host-provided dimensions. Its `animation`
  module owns fan poses, tweens and departing-card animation. `ht_gui/cards.rs`
  supplies game content, choices and fan dimensions; `card_animation.rs` chooses
  which cards depart.
- `ht_battle_view` renders a retained stage from `BattleView::stage`: asset paths,
  image aspect ratios and viewport geometry. Hosts update that resource before
  `BattleViewSystems`. `ht_gui/battle_view.rs` selects artwork and visibility from
  the game phase and travel state. `Stage::scenery` says where the painted floor
  is, how the light falls and what colour it has: the picture is placed so that
  this floor line meets the shoes, and `cast_shadow.rs` lays the silhouette of
  the current pose on it. When adding a background, set its line in
  `battle_view::scenery` below any furniture at 19% and 81% of the width. Frame
  bounds in `battle_poses/frames.rs` must end at the shoes, without empty rows.

These crates do not depend on `ht_core` or load game content or translations.

## Place menus and HUD

`ht_gui/src/radial_menu.rs` anchors place actions to the selected building through
camera projection each frame, clamping and scaling the ring to the map viewport.
Current-place actions use `Game::node_options()` and preserve keyboard numbering;
travel choices use `Game::destinations()`. Unavailable choices remain visible.
The left inspector is replaced by this ring for selected places; the place finder
remains available when no place is selected. `panels.rs` renders stat images from
`assets/ui/icons` with numeric values and localized hover descriptions. SVG sources
and their PNG exports are kept together. The panel above the discard pile always
moves the turn on: roll, stay, end turn. Movement rolls play inside it. Other dice
dialogs retain the rendered die and explanation until acknowledgement,
including after its animation clock has finished.

The menu holds the category toggles. Toggle selections are a union and are saved with the view;
older saves default to no extra categories. Filters affect marker retention
and both picking paths; current and explicitly selected places
remain visible. Fog never supplies a hidden category to a filter. Persistent
place labels are suppressed; hover tooltips give the name, the actions on offer and
whether the business is invented. Everything read or chosen is paper with
an inked edge (`widgets.rs::framed`, `tab`, `primary_button`); navy is table furniture.
`next_steps.rs` renders objective progress and a phase-aware first-turn guide.
Movement guidance shows one suggestion; place menus show actual effects,
conditional victory rewards and unavailable-action explanations before choosing.

The chapter checklist offers a Locate goal control without spending movement.
Find me clears remote inspection and returns focus to the player. Number shortcuts
for place actions are suspended while a different place is being inspected.
Housing tooltips show base rent, its interval and when the next rent check occurs;
action hover details include explicit rent overrides and conditional victory terms.
Dice dialogs use a dedicated Reveal/Continue button; background clicks are ignored.

Action hints use a fixed 240-pixel column and explicit word wrapping at 12px.
Radial buttons are compact labels; effect and rent details appear on hover.
The ring omits Places and End turn; End turn stays in the right turn panel and
Escape closes inspection. Node-option numbering remains unchanged.

Selected routes use animated dotted arcs (`route_arcs.rs`) instead of solid street
paint. They sample the cached road/ride polylines, with connected road pieces merged before Ramer–Douglas–Peucker simplification
(3 map units, including elevation). Meaningful bends remain; geometry gaps are never connected. Dots flow toward the destination using presentation time only; fog still
hides unknown portions. Street geometry remains the source for travel and building
fading. Radial menus have no center panel. Repeated onboarding and filter prose
are omitted; the checklist and short phase cue remain, with travel details on hover.

The map uses the whole window; the right menu is a hidden-by-default overlay,
toggled from the header (Escape closes it). Category toggles live in the header.
`HistoryView::menu_open` is view state, independent of game rules. `ht_dice_view`
docks a d6 preview near the bottom right during travel. The optional opening D4 animates when selected. The separate
Final Exam retains its explicit d20 reveal command.
Sandbox checks use `CARGO_CACHE_RUSTC_INFO=0 RUSTC_WRAPPER=` to avoid caching a
sandbox-denied compiler probe into the user's normal Cargo build.

The current-player scene entry is retained even before destination fog is revealed.
The travelling pawn follows the physical route with small 4-unit hops, landing
on the route surface between hops; it is never lifted to the fog plane. Normal pawn placement resumes at arrival. The pawn is the sole player marker;
the redundant YOU label has been removed.

## Battle dialog boundary

`ht_battle_view::BattleDialog` accepts an optional `Dialog`: translated strings,
fonts, colors, panel bounds, intent/detail lines and controls with opaque action IDs.
The crate owns entity layout, retention, scrolling, hover feedback and pointer input.
Controls emit `BattleAction { revision, action }`; the crate never applies rules.
`BattleUiBlocker` marks the picking panel for host layout/interaction coordination.
`BattleInputSystems` belongs before the host's action dispatcher; presentation data
must be supplied before `BattleViewSystems`.

`ht_gui/battle_view.rs` converts the game state to this data, resolves the current
locale, maps action IDs to roll/play/end-turn/flee, rejects stale revisions and respects
active modals/travel. Map-tooltip suppression remains in the host map system,
which knows when a fight, exam or other modal blocks the map. Artwork remains
retained independently of changes to fight controls. Draft/exam/end screens stay
in the game because their flows are not part of the reusable fight dialog.

## JSON battle controls and mock runner

`assets/battle/actions.json` defines in-game control IDs, order, optional Fluent
label IDs, availability and registered host command bindings. `battle_actions.rs`
loads and validates it at startup; `battle_view.rs` uses the same definitions to
build controls and dispatch their events. This is a UI configuration, not a new
rule/effect interpreter.

Run `cargo run --release -p ht_battle_view --example mock_battle` for a playable
fight. `ht_gui/src/practice.rs` hosts the campaign battle, dice and hand plugins
without the city or a save file. `Game::practice_battle` skips campaign rewards
and world turns. Use `--check` to list opponents and `--enemy ID --seed N` to
reproduce a deal.

With an explicit fixture path, `ht_battle_view::mock` provides JSON states and action
transitions with stale-event protection. `examples/mock_battle.rs` runs these
through the real battle dialog; R reloads valid JSON, Backspace resets, and
`--check` validates without creating a window. `fixtures/negotiation.json` and
`fixtures/crowded.json` cover branching choices and layout stress. See the crate
README for commands and schema examples. Mock scenarios have no `ht_core`
dependency and never mutate a saved game.

Fight feedback is emitted by `Game::drain_battle_feedback()` as transient
`BattleExchange` records. Core records clamped resource changes before round
upkeep and retains the final exchange after the encounter ends. These records
are excluded from save data. `ht_gui/battle_feedback.rs` waits for the matching
dice reveal, translates stat names and routes player/opponent impacts.
`ht_battle_view::BattleImpact` drives alpha-preserving hit shaders and floating
signed numbers; `BattleOutcome` drives short result banners. The shared crate
owns no combat rules. `Dialog::in_scene` places status, intent and actions over
the stage instead of in a side panel. `scene_hud.rs` draws that layout like
the map's: a chip per fighter with effects below it, a paper ticket with the reply,
the actions left above the hand and the primary control in the corner.
`DialogControl::place` puts a control beside the actions or in the corner. The `screen-feedback.json` mock exercises
these visuals with JSON-defined outcomes and artwork (see the crate README).

The discourse redesign uses version-2 game saves. Enemy hand, recyclable pile,
visible response plan, both sides' modifiers, remaining actions and opening choice are saved.
restore validates plan membership and deck conservation. Battle animation queues
serialize individual card outcomes and block further input during feedback.
The `discourse.json` generic mock is a fixed-value UX storyboard, not a rules
simulator. Combat no longer uses the System's d20 spoilers or specialist counters;
world Help/movement utility and the separate memory-based Final Exam remain.

While a pawn travels, the host describes `MapPointer::zoom_only` so wheel zoom
continues without accepting map clicks or drag panning. Keyboard +/- zoom also
runs before the travel input guard. Camera following remains active; menus,
dice dialogs and battles block input as usual once travel finishes.
