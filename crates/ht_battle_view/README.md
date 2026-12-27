# Battle practice

From the workspace root, open a playable fight against Prof. Schmit with the
Liberal Arts practice deck, enemy AI, card effects, opening D4 and pixel art.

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
| Hold Shift and click cards or press 1–9 | Rehearse a sequence using the original hand positions |
| Backspace / Escape while holding Shift | Undo one step / clear the whole preview |
| Release Shift | Discard the preview and return to your original selection |
| Space or Risk D4 | Replace the opening three actions with a roll of 1–4 |
| P | End the turn |
| F | Flee and restart after the result |
| Left / Right | Change opponent with the same seed |
| D | Restart against the same opponent and seed with the next course |
| S | Cycle Summer, Winter, Spring and Autumn with the same course, opponent and seed |
| Backspace | Replay the same fight |
| N | Advance the seed for a fresh deal |
| R | Reload game data and action buttons, keeping the previous fight if validation fails |
| Hold F1 or hover the plan | Read the enemy plan in order |
| Hold F1 during an enemy play | Keep the current card visible until you release the key |
| Hold Space during a timed reply | Shorten the reading time while keeping every hit and sound |
| Click the enemy card or tap Space in Wait mode | Dismiss one centered card and let the move begin |
| Options or F6 | Pause the card sequence and adjust battle speed |
| F7 | Mute or unmute battle sounds for the session |
| F8 | Toggle reduced motion for combat effects |
| Escape | Close a pile, cancel card selection or quit |

Hover **Risk D4** or hold **F1** to check the odds before playing a card.
Press **Space** to roll. The die follows the battle speed and settles immediately
with reduced motion. **Enter**, **Space** or the button below the die reveals
the result early. The result stays until you continue. Crossed diamonds show
lost actions and a green fourth diamond marks an extra action.
For reproducible rolls with the default course, use `--enemy bad_professor --seed 1`
for a four or `--enemy bad_professor --seed 2` for a one.

After the last hit, the opponent’s prop becomes a medal above the result.
Hold **F1** to keep a timed ending on screen. Press **Space** or **Enter**,
or click the banner, to continue early. The enemy reading setting also
controls endings. **Wait** keeps the result up until you dismiss it.
**F8** shows the settled medal without the flight, stamp animation or particles.
Practice then restores the same hand. Try the [three-card victory](#rehearse-a-turn)
against the housing councillor, or keep passing to see the defeat.

Press **P** at the start of the default fight to see the professor’s cards. Each card flies from the opponent to the center of the arena, stays still for two seconds by default, then clears before the move begins. The card shows the joke, move type, order and effect. Hold **F1** for more reading time, or hold **Space** to speed through the cards. **F8** keeps the cards stationary.

In **Battle options**, use ← / → for animation speed (0.5×, 0.75×, 1× or 1.5×)
and ↓ / ↑ for enemy card reading time (1, 2, 3 or 5 seconds, or **Wait**).
You can also click the values. Press Esc, Enter or F6 to resume. The default
speed is 0.75×.

A gold line along the bottom of the illustration shows the remaining reading
time. Changing the reading time while a card is centered gives you the full
new duration. Changing animation speed alone leaves the timer where it was.
**F8** hides the line. In **Wait** mode there is no timer, and each card stays
in the center until you click it or tap Space. Holding Space won’t skip the
next card.

Practice, campaign and Routes share these settings in `battle-options.json`
beside the default campaign save, independently of any run.

The preview assumes you play that card and then end your turn. Orange stripes
show the HP you would lose. Gold stripes show the HP your card takes from
your opponent after their shield. Arrows show how the move changes your
stats. Press Escape to cancel a selection. No action is spent until you play.
Hold F1 to see the response in detail. Gold lines include an enemy perk.
When a perk activates, its description lights up under the enemy’s health.

Look beside each fighter as a hit lands. Blue labels show how much the shield
blocked or whether the strike missed. Orange shows HP lost. A partial block
shows both, and a double strike adds a separate result for the second hit.
Green labels show gains such as Shield and Rush. Pink marks Weak. **F8** keeps
these labels stationary.

### Compare bachelor courses

```sh
target/release/examples/mock_battle --enemy bad_professor --seed 178 --course law
```

Hold **Shift** and press **2**, **5**, **3**. Release **Shift**, tap **D**
to restart with the next course, then rehearse the same three positions.
Schmit opens with the same 6 damage every time.

| Course | Damage dealt | HP lost | What the three cards do |
| --- | ---: | ---: | --- |
| Law | 7 | 3 | File twice, then spend both documents on *Ask My Flatmate*. |
| Computer Science | 9 | 4 | *Liquid Dinner* boosts both hits. *Château du Tap* clears the debt before the attack. |
| Social Work | 4 | 2 | Recruit, block 4, then Rally. Your ally sticks around to shield you next round. |
| Liberal Arts | 3 | 3 | Bank one ally and one file while setting up a Double. |

To see the animations, release **Shift** and play **2**, **4**, **2**,
pressing **Enter** after each number and waiting for the animation.
The fan closes each gap as cards leave. In Law, look for a pile of files
at Schmit’s feet. Computer Science sends two cups along separate arcs.
For Social Work, try **2**, **1**, **1** to recruit both classmates
before the Rally. **F8** keeps the classmates visible and still.

Use `--course liberal-arts` (default), `law`, `computer-science` or `social-work`.
The original `--deck mixed|paperwork|caffeine|union` commands still work. Use `--check` to print the opening hand without a window. An
explicit `--hand` overrides the opening five even when you cycle decks.
Leave it off to compare the natural draws. To simulate a deck against
every opponent, run `cargo run --release -p ht_core --example battle_balance -- 500 social-work`.

### Compare battle seasons

```sh
target/release/examples/mock_battle --enemy landlord --course law --seed 4 --season autumn
```

Press **S** to cycle all four [battle seasons](../../CARDS.md#battle-seasons).
The starting hand stays the same. In Autumn, hover an attack and watch how
breaking the landlord’s shield changes the forecast. Rehearse spending your
last action to remove the Deadline bonus. **Backspace** keeps the selected tier.
Add `--check` to print the opening stats, perk and hand without a window.

On this Autumn deal, keep the three actions. Hold **Shift** and press **1**,
**4**, **5**. Two Guards bring Law to three files. The Appeal spends all
three, breaks the landlord’s shield and leaves just 1 incoming damage.
To play the sequence, release **Shift** and play **1**, **3**, **3**, confirming
each with **Enter** as the fan closes the gaps. The replay below wins at 1 HP.

```sh
cargo run --release -p ht_core --example battle_balance -- 500 --seasons
target/release/examples/battle_balance 100 --season winter --compare
target/release/examples/battle_balance --replay landlord law 4 --season autumn --setup
```

The first command tests all 16 season and course pairings with the Setup
strategy. It reports regular opponents separately from the thesis supervisor.
Rounds counts regular fights. Each matchup starts with the course deck and
earned opening perk, without extra cards from chapter drafts or prior fights.
Without a season flag, both programs start in Summer.

Regular opponent win rates on the bundled data, seeds 0 through 499, with
each opponent weighted equally and the player keeping three actions.

| Season | Liberal Arts | Law | Computer Science | Social Work |
| --- | ---: | ---: | ---: | ---: |
| Summer | 94.9% | 93.7% | 91.4% | 91.5% |
| Winter | 76.5% | 72.4% | 69.9% | 74.9% |
| Spring | 60.3% | 58.1% | 55.5% | 54.2% |
| Autumn | 46.2% | 42.0% | 45.8% | 47.1% |

These numbers measure the automated player's performance. In Autumn, Computer
Science can steal both points of opening shield with *Footnote 12*.
Social Work can play *Which Bit?* before a Rally to weaken the
reply and add 2 to its first hit.

### Test balance and replay a deal

Compare all four courses over seeds 0 through 499, with the same opening hand
and enemy plan for each strategy within a matchup.

```sh
cargo run --release -p ht_core --example battle_balance -- 500 --compare
```

| Column | What it measures |
| --- | --- |
| Greedy | The original bot scores cards one at a time. |
| Plan | Win rate after rehearsing every legal sequence, including early passes. It prioritizes a knockout, survival, then the HP margin after the visible reply. |
| Setup | The current campaign bot uses the same search with a longer view. It adds two points per ally or Grit, one per file, and subtracts one per debt when scoring surviving turns. |
| D4 | Plan with a real opening roll. Rolling consumes a random draw, so later rounds can differ even on a three. |
| Rounds | Mean length of Plan fights, including losses. |
| Replay | First seed where Plan won and Greedy lost. A dash means no such deal in the sample. |

Each course ends with win counts by die face. These simulations use starting
decks and public information. They measure how the strategies perform in
practice. Campaign upgrades and human play can change the results.

Print a playthrough for one deal, then open the practice command it prints.

```sh
target/release/examples/battle_balance --replay bad_professor liberal-arts 10
```

Hold **Shift** and use the bracketed numbers to preview a round. Release
**Shift**, then follow the numbered plays with **Enter** after each one.
These numbers account for cards sliding into empty slots. Press **P** at
each pass. Add `--roll` or `--setup` to print the other strategies.

### Try a comeback with Social Work

```sh
target/release/examples/mock_battle --enemy landlord --course social-work --seed 3
```

Keep three actions. Use these **live card numbers** with Enter after each
one, waiting for the animation. Press **P** between rounds.

| Strategy | Round 1 | Round 2 | Round 3 | Result |
| --- | --- | --- | --- | --- |
| Plan | 1, 3, 2 | 3, 3, 2 | 3, 3, 3 | The landlord takes your last 5 HP. |
| Setup | 2, 3, 2 | 1, 4, 1 | 1, 4 | You win with 2 HP left. |

Setup takes two extra damage on the first reply. Playing *Mum Sold the Car* twice gives two allies and two sources of Grit. In round three,
play *Which Bit?* to build Chain, then *Tenants’ Meeting*.
Both hits benefit from the accumulated Power and the Rally finishes the fight.

Run `target/release/examples/battle_balance --replay landlord social-work 3`
with and without `--setup` to see the original Shift positions as well.

### See critical health

Use seed **122** to try a last-minute escape against the professor.

```sh
target/release/examples/mock_battle --seed 122
```

1. Press **P** immediately. The student drops to 2 of 12 HP and leans on one
   knee. Look for a heart beside the HP total and **LETHAL REPLY** in the plan.
2. Select **Plus lentement…**. The preview warns that this card alone
   leaves you open to defeat. Look for two blue hearts in the fan.
3. Play the card to steal one shield and weaken the professor. Choose
   **Three Copies** (♥ 2) or **I’m Skint** (♥ 1).
4. Press **P**. Playing Three Copies blocks all five damage and sends the professor's
   book flying back. Playing I’m Skint blocks four and leaves you with one HP.

**F7** mutes the heartbeat along with the other sounds. **F8** stops the edge
pulse. **Backspace** restores the healthy starting pose.

### Find a combo

With at least two actions left, hover or select a setup card. A mint outline
marks attacks that would deal more damage if played immediately afterward.
The mint **+N** shows extra HP lost by the opponent across all hits, after
shields and capped at their remaining HP. The gold value on an attack shows
the strength you already have. The forecast at the top still assumes you play
only the selected card and pass.

When passing would lose the fight, a blue **♥ N** marks a card that can
save you. The number is your HP after the entire enemy reply. With no
card selected, look for a single play that works. Hover a setup to find
two-card escapes where neither card alone would save you. Play the setup
first and the follow-up second. The forecast assumes you then pass.

### Decide whether to spend shield

A red **♥ 0** warns that a play would turn a survivable reply into a defeat.
It also replaces a mint damage bonus when that combo would still leave you
at zero HP. The prediction assumes you pass immediately after the indicated
play. A gold **KO** means the opponent will go down before they can reply.

In the seed **122** fight above, play **Plus lentement…** and inspect
**Three Copies**. Dotted blue receipts show the shield you could
gain. Play Three Copies, then inspect **Student Discount**. A gold coin
over the receipts shows that you would spend all five shield. You could hit
the professor for eight, but the reply would take your last two HP. Press
**P** to keep the shield and survive.

### Rehearse a turn

Try two orders against the housing councillor.

```sh
target/release/examples/mock_battle --enemy politician --seed 122 \
  --hand polite_excuse,cry_a_little,show_student_card,ask_nicely,deep_breath
```

1. Hold **Shift** and press **1**, then **2**. Violet numbers show the
   order in the fan. Watch **Student Discount** climb from 2 to 8
   to **14** as the guards build six shield, two files and a +2 bonus.
   When **KO** appears, press **3**. Student Discount keeps its 14, the other
   two cards dim and the councillor gets no reply.
2. Keep holding **Shift**, press **Escape**, then try **1**, **3**, **2**.
   The pass stays at 8. The last guard blocks 3 of the 4 coming back.
   Press **Backspace** to undo that guard and see the full reply again.
3. Release **Shift**. You still have the original hand, three actions and
   the choice to roll the D4. To play the winning sequence, play the
   leftmost card three times. Press **1** then **Enter** for each card
   and wait for its animation before playing the next.

### Try Double Espresso

```sh
target/release/examples/mock_battle --enemy thesis_supervisor --seed 42 \
  --hand energy_drink,ask_nicely,ask_nicely,deep_breath,polite_excuse
```

Press **1**. Both copies of Billable Hours show **+6** since Rush adds
three to each hit. Press **Enter**, then play the leftmost card twice with
**1** and **Enter**, waiting for each animation. The two attacks deal 8 and
9 damage. A named combo briefly pauses on the first hit that deals HP damage.
**F8** keeps the hints and captions while disabling the pulse, pause and particles.

For a tougher choice, repeat the same deal with `--seed 122`. Hold **Shift**
and press **1**, **2**. The first Billable Hours shows **4+4**. The second shows
**5+4** because Espresso banked a bonus for the next hit. The supervisor
can still defeat you. The blue hearts on **Gimme a Second** and
**I’m Skint** show two ways to survive with your last action.

### Block an enemy combo

```sh
target/release/examples/mock_battle --enemy bad_professor --seed 1867 \
  --hand polite_excuse,cry_a_little,ask_nicely,deep_breath,polite_excuse
```

Hold **F1** and look for the arrow from Expose to the first book attack.
Press **P** to see Paywall to Graduation take 6 HP, then another book take 4.
Press **Backspace** after the reply. Play the leftmost card twice using
**1** and **Enter** to build 6 shield, then press **P**. The first book
now shows **Combo denied!** and the second still costs 4 HP.

For a shorter example, run `target/release/examples/mock_battle --enemy police --seed 12`
and press **P**. Each deal below opens with just the signature pair.

| Opponent | Seed | Combo |
| --- | ---: | --- |
| `aggressive_drunk` | 12 | Happy Hour, Visiting Hours |
| `bad_professor` | 8 | Paywall to Graduation |
| `beggar` | 6 | The Price of a Coffee |
| `campaigner` | 6 | Taken Out of Context |
| `christmas_vendor` | 0 | Christmas on Credit |
| `exam_proctor` | 6 | Academic Gag Order |
| `expensive_waiter` | 6 | Gratuity at Gunpoint |
| `fake_collector` | 6 | Double Your Donation |
| `gare_dealer` | 6 | Two for One |
| `housing_office` | 9 | Homeless Pending Approval |
| `landlord` | 8 | Kidney-Backed Mortgage |
| `petition_scammer` | 6 | Sign Here and Here |
| `pickpocket` | 6 | Now Check Your Pockets |
| `police` | 12 | Guilty of Being Outdoors |
| `politician` | 6 | Eviction by Consensus |
| `sabotaging_colleague` | 6 | Posthumous Co-Author |
| `shift_manager` | 12 | Overtime at Your Funeral |
| `thesis_supervisor` | 9 | Death by Revision |

### Compare enemy tactics

The opponent chooses a reply before you act. From round two, their
priorities depend on the public board. The order stays fixed while you
rehearse. Watch the line under their HP for changes to the first hit.

Try the same two Double cards against police and the professor.

```sh
target/release/examples/mock_battle --enemy police --seed 12 \
  --hand ask_nicely,ask_nicely,polite_excuse,third_coffee,deep_breath
```

Hold **Shift** and press **1**, then **2**. The first Double counts as one
attack card. The second raises the fine from 4 to 6 HP. **Backspace**
removes the second attack and its penalty.

```sh
target/release/examples/mock_battle --enemy bad_professor --seed 0 \
  --hand polite_excuse,cry_a_little,ask_in_writing,ask_nicely,ask_nicely
```

On each of the first three turns, play the leftmost Guard with **1**
then **Enter**, wait for the animation, then press **P**. You enter round
four with 3 HP. Hold **Shift** and press **1**, **2**. This time the second
Double meets the quota and turns a lethal reply into a 2 HP loss.

Four more practice setups use the same command with different arguments.
The numbered sequences below are rehearsals with **Shift** held.

| Enemy | Seed | Five IDs for `--hand` | What to try |
| --- | ---: | --- | --- |
| `politician` | 12 | `ask_nicely,ask_nicely,polite_excuse,third_coffee,deep_breath` | Pass once. Try **1**, **2**. The reply falls from 7 to 5 to 4 as you break the shield. |
| `landlord` | 294 | `annotated_folder,show_student_card,ask_nicely,third_coffee,deep_breath` | Pass twice. **1** files a dispute, cutting rent from 4 to 3. **2** spends that file, restoring the 4 HP bill. |
| `shift_manager` | 12 | `polite_excuse,ask_nicely,deep_breath,third_coffee,show_student_card` | **1**, **2**, **3** ends on Recover. Clear with **Escape** and try **1**, **3**, **2**. Only the second order costs an action next turn. |
| `thesis_supervisor` | 1 | `ask_nicely,polite_excuse,cry_a_little,show_student_card,deep_breath` | Press **Space** to roll a 4, then **Enter** to dismiss the die. Try **1**, **2**, **3**, **4**. At 14 HP the supervisor enters Viva without the 3 shield. Your guards are spent and the reply hits for 7. |

### Choose the opening hand

Use five comma-separated student IDs from `assets/data/cards.json`. Backspace restores them. Switching opponents or changing seed keeps the requested hand. Extra cards replace starter cards for this practice session only.

```sh
target/release/examples/mock_battle --enemy police --seed 42 \
  --hand polite_excuse,deep_breath,show_student_card,third_coffee,mothers_sacrifice
```

Press **1** then **Enter** for I’m Skint. Wait for the animation, then repeat for Gimme a Second. Select **1** again. Student Discount previews 10 damage, spending your 3 shield, the +3 chain and one file. The police reply rises from 3 to 6 HP. Commit with **Enter**, then press **P**. Round two starts with the coffee held by the police.

Keep `--seed 42` and try these hands by playing the leftmost card three times. Keep all three opening actions.

| Opponent | Value for `--hand` | What to watch |
| --- | --- | --- |
| `thesis_supervisor` | `energy_drink,ask_nicely,ask_nicely,deep_breath,polite_excuse` | Double hits for 8 and then 9. The supervisor starts Viva with 13 HP and 3 shield. |
| `landlord` | `mothers_sacrifice,group_chat_support,portuguese_cafe,cry_a_little,show_student_card` | The café regulars deal 5. Both allies stay and give 2 shield next round. |
| `shift_manager` | `mom_sent_money,deep_breath,show_student_card,ask_nicely,third_coffee` | Borrow 2 shield and clear the debt. Cash In deals 9, but that third action triggers Overtime. |

For a headless breakdown of wins and average rounds against each opponent, run `cargo run --release -p ht_core --example battle_balance -- 200`. It uses the automatic player with the standard deck and three opening actions.

### Default deals

For a repeatable combo, start with the default seed **1867**. Press **5** then
**Enter** for Cry in Triplicate, **3** then **Enter** for Gimme a Second and
**2** then **Enter** for Billable Hours. Wait for the controls to return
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
| 1 | 4, 3, 1, then P | Coffee boosts both receipts of Double Espresso. Three Copies absorbs the reply. |
| 2 | 3, 2, 1 | Cry in Triplicate files the Appeal. Gimme a Second clears the coffee crash. Cash In triggers Death by Appendix for exactly 7 damage after shield. |

To compare two plays, restart the councillor fight with Backspace. Play **3**
then **Enter** to play Three Copies. Select **2** to preview Cash In.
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
and `harmful` flag. Use a zero amount for standalone text such as “Miss”.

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
