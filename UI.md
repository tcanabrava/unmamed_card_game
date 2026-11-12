# UI features

The game installs three Bevy plugins from `ht_gui`:

| Plugin | Owns |
| --- | --- |
| `CityMapPlugin` | City camera/light, terrain, fog, navigation, 3D markers, picking, labels, minimap and weather. |
| `DicePlugin` | Cached dice meshes and numbered materials, isolated dice camera, roll dialog and roll presentation clock. |
| `CardsPlugin` | Hand root, card motion, pile stacks, pile input and read-only pile browser. |

The host supplies game/UI state, fonts, the save session and the initial camera
(from CLI options or a resumed run). Plugins register their own resources, startup
and update systems. They are game feature plugins, not standalone generic widgets.
`UiStage` orders input, map updates, panels, presentation, dialogs and map overlays.
Map sizing runs after camera projection updates and **before transform and
visibility propagation**. Projected labels run after camera transforms propagate.

## Redraws and camera motion

Map nodes retain their entity groups while their displayed state is unchanged.
Changing an inspection updates the affected groups; unchanged nodes and labels
stay in place. New runs/maps replace the map root. Destinations are calculated
once per map update rather than once per building. Picking a hand card and reading
dialogue do not dirty the map. The hand has its own root and only rebuilds for hand,
selection, phase, pile-count or window-size changes.

Markers receive their screen-constant scale before children acquire their global
transforms. This prevents the single frame of full-size geometry during a rebuild.
Wheel input accumulates a target zoom; the displayed zoom approaches it over time.
Camera tilt and marker sizing use the displayed zoom. Camera glides and inspected
roof-height offsets also ease rather than snapping.

## Cards and piles

Click a card to bring it to the centre of the screen, leaving the fan visible.
Click again/Enter to play it, or right-click/Escape to return it. Encounter modifiers
stay marked in gold in the hand; their central preview does not cover neighbouring
cards. The fan reserves space for two clickable stacks: draw on the left, discard
on the right. Both show counts; discard also shows the top card's name.

The discard browser exposes all student discard cards, newest first. Inspection
never plays a card or changes the turn. The draw browser exposes **only** the
`Game::revealed_draw_cards()` result. Without a grant it shows a face-down notice
and count; it does not enumerate or label the hidden deck.

`Been There Before` is a Help card with `peek: 3`. It reveals up to the next three
cards in draw order without drawing, shuffling or reordering. The grant lasts until
the next actual draw. A full hand that prevents drawing does not consume the grant.
An empty draw pile is not reshuffled merely to permit a peek. Peek state is saved
with the game and checked against the actual deck prefix on resume. Avelune and
Brumere each receive one copy in their starting support deck; the deck remains
12 cards with four Help cards. The card is also available in the ordinary card pool.

A pile browser blocks gameplay and map input until closed. Opening/closing it or
reading a card advances no game time. New runs reset the browser. Core peek access
survives saving; the pile browser itself is a temporary view.

## Screens

The opening menu has New Game, Credits and Quit on black. New Game shows each
fictional country's name and flag. Only the selected country's description and
lock requirement appear. Its only navigation buttons are Start and Back.
Difficulty is hidden until the first recorded campaign win, then uses an
easy/normal/hard dropdown without map-size or resource explanations. Before that
win, new games use Normal. Existing saves and campaign progress remain compatible.

The in-game HUD shows stats and the chapter objective. Location and turn stage
stay in the sidebar. Repeated control instructions, setup numbers and the hand
tutorial banner are removed. Card and place details appear on selection. The
latest event stays visible; History expands the complete log. Menu, Save and
Resume use short labels; keyboard shortcuts remain available. Resume has its own
screen rather than adding controls to New Game. Credits list the engine, map,
elevation and font sources and identify the countries/flags as fictional.

```sh
RUSTC_WRAPPER= cargo build --release --offline
./target/release/hostile_takeover --prepare-playtests target/playtests
./target/release/hostile_takeover --show-run-chooser --screenshot target/menu.png
./target/release/hostile_takeover --pick-card 0 --screenshot target/card.png
./target/release/hostile_takeover --show-pile draw --screenshot target/locked-deck.png
./target/release/hostile_takeover --resume \
  --save-file target/playtests/fixtures/10-peek-avelune.json \
  --show-pile draw --screenshot target/peek.png
```

`--show-pile draw|discard` is a developer preview. It opens the normal browser and
never grants permission to inspect the draw pile.

## Turn guidance and story moments

The right panel keeps your current location in view and highlights the current
part of the turn: Roll, Travel or Act. Encounters, reward choices and the defence
have their own instructions instead of a generic pointer to another panel.
The Intro chip replays the arrival without restarting the run.

`assets/dialogue/moments.json` contains the three later chapter introductions,
the first-encounter explanation and the defence introduction. These appear only
for nationality campaigns. A chapter introduction waits until its reward-card
choice has finished. Acknowledged moments are stored in the core save; loading
does not replay them. Saves made before this field existed load with no moments
acknowledged. Replaying the arrival leaves these acknowledgements intact.

History is scrollable, newest first, with the latest event shown while collapsed. The HUD/sidebar and encounter overlay now
have separate render roots and view signatures. Reading a card updates the hand
and encounter controls while preserving HUD/history entities and scroll position.

Resuming a run marks its stored dice result as already presented. The result stays
in history/encounter details; its animation does not replay over story or action
panels. A subsequent rules roll still starts the normal dice presentation.

Encounter controls show current/maximum Resolve and Patience alongside their pips,
with short Pass and Flee consequence text;
the panel names the place Flee returns to. Selected modifiers are labelled Remove,
Help cards say no roll, and Action cards say Answer. The control row wraps rather
than pushing the retreat buttons outside the panel when a card has a long name.

Selected card hints show play timing, modifier/counter bonuses or a short
read-only reason. Help previews say no roll and that modifiers are kept. Hints
grow upward from the selected card. Availability guidance is checked against
core acceptance for every card before rolling and during encounters.

Card titles and kinds remain visible while the body scrolls inside the playing-card
frame. Long outcomes and counter lists can be read in the hand, reward choice and
pile browser without covering adjacent cards.
