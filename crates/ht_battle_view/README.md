# Battle view prototypes

`ht_battle_view` renders host-supplied dialogs and emits `BattleAction` messages.
It has no dependency on Hostile Takeover's rules or content.

Launch a mock without starting the game:

```sh
cargo run --release -p ht_battle_view --example mock_battle
cargo run --release -p ht_battle_view --example mock_battle -- crates/ht_battle_view/fixtures/crowded.json
```

The default is `fixtures/negotiation.json`: a four-state encounter with different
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
