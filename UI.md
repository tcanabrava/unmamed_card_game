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

The map and battle share an illustrated fan. Before the movement roll, mint
edges mark playable cards. Help and travel badges show their map effects.
Choosing a destination or place action lowers the fan and dims the cards.
A battle raises the same arc and shows the live values and combo hints.

After you arrive, a short pixel wipe changes the map into the arena beneath
the fan. The map returns after the verdict. Press Space or Enter during the
wipe to skip it. The skip leaves your three actions intact. Press again to
risk the optional D4. F6 adjusts the animation speed and F8 skips the wipe
with reduced motion. Practice and resumed battles open directly on the arena.

Hover to raise a card and spread its neighbours. Click to pin it in place.
On the map, the panel above it shows when to play it, the full effects and
costs, its combat action and the joke. Click again or press Enter to play
an available card. Right-click or Escape clears the selection. Draw and
discard stay at the edges of the fan.

On the map, the played card travels to Discard. New cards come from Draw.
Coloured labels show the changes to cash, grades and Social after limits
apply. Peek shows how many cards you can inspect. Travel cards add to the
bonus above the movement die until the next roll. F8 keeps the labels in
place and skips the flying card and sparks.

Click Draw or Discard to inspect an illustrated fan. Click a card, press its
number (1–9) or use Left and Right to raise it. Home and End jump to the first
and last visible cards in the pile. Tab switches piles and Escape closes the browser.
These controls also work in battle practice. Inspecting a card leaves the
hand selection and turn unchanged.

Discard shows all discarded cards, newest first. Draw shows only the
`Game::revealed_draw_cards()` result, numbered in draw order. Without a
Peek grant, a nonempty pile shows a single card back and the total count.

`Flash Last Year’s Scars` is a Help card with `peek: 3`. It reveals up to the next three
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

## The first turn

A new game does not show the whole interface at once (`opening.rs`):

1. **Station.** Close on the student, with the story below. No HUD, cards or pins.
2. **City.** The camera pulls back until the city fills the window and the student is
   tiny. Then a friend's message and the die appear side by side.
3. **Rooms.** After the roll only the rooms in reach have rings, in gold; other places are
   dimmed but still open. If no room is in reach, every reachable place has its usual ring.
4. **Viewing.** On arrival the numbers appear. The cards wait for the first fight, or for
   round 2.

Any key or click ends a camera move, and Escape skips to the usual map. Reduced motion
has no camera moves. Nothing is saved: the stage follows from the game, and a run resumed
after the story starts with the usual map.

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

Selection hints use the same timing rules as the hand. Tests compare them
with the actions accepted by the game before rolling and during encounters.

## Chapter rewards and Routes study

The reward, study and pile screens share the illustrated fan and navigation
keys. Each card's text scrolls independently so the title and art stay in view.
The fan shows up to five cards on a wide screen and keeps the selected card
in view when the window shrinks.

At a chapter exit, inspect the choices before pressing Enter or clicking
the gold button to keep one. A mint strip marks cards that suit your Bachelor
course. The button tells you whether the card goes into your hand or into
the discard pile when your hand is full.

At a Routes study stop, each badge shows the current and upgraded values.
The card text describes the result after upgrading. Enter or the mint button
upgrades every copy of that card for the run. Press B or click Boss shield
to spend the study turn on extra opening shield for the boss instead.

## Stores

A known place with a store carries a small tag on its badge: a card with a plus to
buy, with a minus to remove. It has one more entry in its menu, and its map tooltip lists
the cards on sale. The store is a card fan like the chapter reward: arrows or
number keys browse, Enter makes the deal, Escape leaves. The header shows money,
deals left this round and deck size. When no deal is possible the button says why.
The recycling list is sorted by card, so it never gives away the draw order.

## Rarity

Rarity is told by how official the paper is, never by a frame colour. A common
card is a **photocopy** on greyish copy paper. An uncommon one carries a
perforated fiscal **stamp**. A rare one is **notarised**: parchment with a wax seal
and ribbons. The shapes stay visible in a fanned or tucked hand, and the full card
also names its kind.
