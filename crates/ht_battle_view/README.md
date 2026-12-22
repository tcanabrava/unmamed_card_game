# Battle practice

From the workspace root, open a playable fight against Prof. Schmit with the
campaign starting deck, enemy AI, card effects, opening D4 and pixel art.

```sh
cargo run --release -p ht_battle_view --example mock_battle
```

The example keeps every fight in memory. Winning, losing or fleeing replays the
same opening after the result animation. It never loads or writes a campaign save.

| Control | Effect |
| --- | --- |
| Hover a card | Preview its effect and the reply |
| Click a card, then click it again or press Enter | Lock the preview and play |
| 1–9, then Enter | Select a card by its position, then play it |
| Space or Risk D4 | Replace the opening three actions with a roll of 1–4 |
| P | End the turn |
| F | Flee and restart after the result |
| Left / Right | Change opponent with the same seed |
| Backspace | Replay the same fight |
| N | Advance the seed for a fresh deal |
| R | Reload game data and action buttons, keeping the previous fight if validation fails |
| Hold F1 or hover the plan | Read the enemy cards in order |
| F7 | Mute or unmute battle sounds for the session |
| F8 | Toggle reduced motion for combat effects |
| Escape | Close a pile, cancel card selection or quit |

The preview assumes you play that card and then end your turn. Orange stripes
show the HP you would lose. Gold stripes show the HP your card takes from
your opponent after their shield. Arrows show how the move changes your
stats. Press Escape to cancel a selection. No action is spent until you play.
Hold F1 to see the response in detail. Gold lines include an enemy perk.
When a perk activates, its description lights up under the enemy’s health.

For a repeatable combo, start with the default seed **1867**. Press **5** then
**Enter** for Cry in Triplicate, **3** then **Enter** for Inhale Free Samples and
**2** then **Enter** for Invoice the Insult. Wait for the controls to return
after each move. The striped health forecast drops from 10 to 7 to 5. The first
receipt spends all three gold pips for 4 damage and triggers **Weaponised
Bureaucracy**, then the second deals 1. F8 keeps the poses, caption and
damage numbers while suppressing the burst and backdrop dimming.
Press **P** to watch the professor's reply. Round two starts at 7 HP against 15.

Use the arrow keys to try the other fighters. Each has an idle gesture, windup,
release, guard, hit reaction and outcome poses. The proctor shares the thesis
supervisor's drawings. A full block plays a clang. If a hit also costs HP,
you hear both the block and the impact. A combo chime plays once, on the first
hit that gets through.

For a two-round win against the housing councillor, start with
`target/release/examples/mock_battle --enemy politician --seed 115`.
Keep the three actions, press Enter after each number and wait for each move.

| Round | Keys | What to watch for |
| --- | --- | --- |
| 1 | 4, 3, 1, then P | Coffee boosts both receipts of Double Espresso. The paper bunker absorbs the reply. |
| 2 | 3, 2, 1 | Guard and Expose set up The Luxembourg Tax Loophole. Cash In spends the shield and ends the fight. |

To compare two plays, restart the councillor fight with Backspace. Play **3**
then **Enter** to build the paper bunker. Select **2** to preview Cash In.
It spends all four shield and leaves you open to four damage. Switch to
**1** to preview the double strike. It keeps your shield and blocks the reply.

Choose an opponent and seed or list the available opponent IDs without opening a window.

```sh
target/release/examples/mock_battle --enemy police --seed 42
target/release/examples/mock_battle --check
```

Use `--assets DIR` to point to a complete alternate assets directory.
Use `--screenshot FILE.png` to capture the opening and quit.

## JSON storyboards

The view library stays independent of game rules. Only the example uses the GUI
host as a development dependency. Pass a JSON path to run a fixed storyboard.

```sh
cargo run --release -p ht_battle_view --example mock_battle -- crates/ht_battle_view/fixtures/negotiation.json
cargo run --release -p ht_battle_view --example mock_battle -- crates/ht_battle_view/fixtures/crowded.json
```

`fixtures/negotiation.json` is a four-state encounter with different
choices, a disabled option, victory and retreat. `crowded.json` exercises long
labels, extra controls, scrolling and smaller windows.

While the window is open:

- **R** reloads the file and returns to its initial state. Invalid edits display
  an error and keep the last valid mock running.
- **Backspace** resets the current scenario.
- **Escape** quits.
- Clicking a control logs its ID and follows its `next` state, if present.

Edit the JSON and press R; no Rust rebuild is needed. Validate without a window:

```sh
cargo run --release -p ht_battle_view --example mock_battle -- --check crates/ht_battle_view/fixtures/negotiation.json
```

A minimal mock:

```json
{
  "title": "My battle idea",
  "initial": "start",
  "states": {
    "start": {
      "heading": [{"text": "An opponent", "size": 24, "bold": true}],
      "intent": [{"text": "What will you do?"}],
      "actions": [{"id": 50, "label": "Make an offer", "next": "done"}]
    },
    "done": {
      "heading": [{"text": "Offer accepted"}],
      "actions": [{"id": 90, "label": "Again", "next": "start"}]
    }
  }
}
```

Optional top-level `width` defaults to 520 pixels. States accept `heading`,
`intent`, `details`, `footer` and `actions` arrays. Text accepts `size`, `bold`
and an RGB `color` array of numbers from 0 to 1. Actions accept `id`, `label`,
`enabled` (default true) and optional `next`. IDs must be unique within a state;
all target states must exist. Unsupported fields are rejected to catch typos.
Transitions are mock behavior, not a combat engine: the production host remains
responsible for legality, effects, randomness and persistence.

## In-game controls

Hostile Takeover loads `assets/battle/actions.json` at startup. The order in the
file determines button order. IDs are opaque to the view, and the host maps
`command` to `play_selected`, `pass`, `roll` or `flee`. A `label` is an optional Fluent
message ID; omitting it preserves the game's dynamic/default label. `enabled`
controls button availability; disabled button events are rejected by the host.
The selected-card control is shown only when a card is selected.

Restart the game after editing that file. This config controls the dialog's
buttons, not the combat rules or other input paths such as keyboard shortcuts
and card interactions. Adding a genuinely new game command requires implementing
its rules in the host; a mock can freely use new action IDs and transitions.

## In-scene feedback preview

From the workspace root:

```sh
cargo run --release -p ht_battle_view --example mock_battle -- --assets "$PWD/assets" crates/ht_battle_view/fixtures/screen-feedback.json
```

This fixture exercises successful attacks, enemy hits and recovery using the
same shader flashes, floating resource numbers and result banners as the game.
Set `in_scene: true` to place controls over the scene. Optional `stage` supplies
`background`, `player` and `opponent` asset paths relative to `--assets`.
Actions may provide `feedback` with `title`, `detail`, `positive`, and `impacts`.
Each impact has a `target` (`player` or `opponent`), signed `amount`, `label`
and `harmful` flag (red for harmful, green for recovery).

The host emits `BattleOutcome` and `BattleImpact` messages after resolving rules.
The view does not decide whether attacks succeed or how damage is calculated.
In-game feedback uses actual clamped resource changes and waits for the dice
reveal; transient feedback is not saved or replayed when loading a game.

## Discourse storyboard

```sh
cargo run --release -p ht_battle_view --example mock_battle -- --assets "$PWD/assets" crates/ht_battle_view/fixtures/discourse.json
```

This is a fixed-value UX storyboard: compare Attack, Defense, Power-Trip and Web
Search, then observe a defended or undefended response. It does not simulate the
rules or roll dice. Real battle rules are in `ht_battle`; JSON host deck powers
and turn flow are documented in `assets/battle/README.md` at the workspace root.
