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

## Opening and previews

The new-run/resume chooser has an opaque black background, ready for later artwork.
The arrival scene and nationality descriptions are authored in
`assets/dialogue/arrival.json` and `assets/data/nationalities.json`.

New card/deck data changes the save compatibility signature; start a new run or
regenerate developer fixtures after this update. Campaign unlock files remain
separate from run saves.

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

Latest events are scrollable, newest first, so a long history cannot push the
most recent result below the window. The HUD/sidebar and encounter overlay now
have separate render roots and view signatures. Reading a card updates the hand
and encounter controls while preserving HUD/history entities and scroll position.

Resuming a run marks its stored dice result as already presented. The result stays
in history/encounter details; its animation does not replay over story or action
panels. A subsequent rules roll still starts the normal dice presentation.

Encounter controls show current/maximum Resolve and Patience alongside their pips,
and explain the win condition. Pass and Flee explicitly say that the intent hits;
the panel names the place Flee returns to. Selected modifiers are labelled Remove,
Help cards say no roll, and Action cards say Answer. The control row wraps rather
than pushing the retreat buttons outside the panel when a card has a long name.

The hand explains card timing for each phase. Bright cards are usable now; dim
cards remain readable. A selected unavailable card explains when it can be used.
Action previews separate selected roll modifiers from the intent-counter bonus
and mention that the System can oppose the roll. Help previews explain that
there is no roll and selected modifiers remain in hand. The guidance banner
grows upward from the selected card, keeping multiline instructions clear of
its face. Availability guidance is checked against core acceptance for every
card in both the before-roll and encounter phases.
