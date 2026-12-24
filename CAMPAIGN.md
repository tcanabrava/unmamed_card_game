# Four arrivals

The GUI opens with New Game, Credits and Quit on black. New Game shows country
names and fictional flags. Only the selected country has a description.
Choose a [bachelor course](CARDS.md#bachelor-courses) below the flags. Start
begins the three-page arrival dialogue. Back returns to the opening menu.
Difficulty is hidden until the first graduation, then uses an easy/normal/hard
dropdown without resource or map-size explanations. All four selectable countries and nationalities are **fictional**.
They are not proxies for particular real countries or populations.

| Order | Country / nationality | Starting cards | Starting grant |
| --- | --- | --- | --- |
| 1 | Avelune / Avelunian | More support | 100% |
| 2 | Brumere / Brumerian | More support | 65% |
| 3 | Cindrel / Cindreli | Less support | 100% |
| 4 | Dovaryn / Dovaryni | Less support | 65% |

Only Avelune is initially available. Graduate to unlock Brumere, then Cindrel,
then Dovaryn. Failed runs can be retried; previously unlocked nationalities remain
playable. Completing all four preserves access to all four.

Nationality changes the **starting** deck and grant. All students start with the
same grades, social score and ECTS for their selected map difficulty. The city,
encounters and later support payments also remain the same. With the Normal map,
starting money is €800 / €520 / €800 / €520. Easy and Hard use their own baseline
funding before the same percentage is applied. These are initial design values,
not a claim of measured human balance.

Each starting deck has 12 cards and uses the same draw rules. The more-supported
decks contain four guaranteed-outcome Help cards; the less-supported decks replace
that help with actions that require a roll. The story describes recognition of
documents, access to contacts and unequal grant decisions. These are differences
in **how the surrounding system treats the student**, not intelligence, effort,
character or national culture.

## Burnout and recovery

At zero Social, movement is halved. The counter next to the chapter name
shows how many turns remain before burnout. Reach 3 Social to clear it
immediately. A Help card played before the bus roll can restore full movement
that same turn. A later drop to 1 or 2 Social leaves the counter off.

While the counter is active, **Call home** is available at any stop, even
during a closure. It gives +3 Social, costs no money and ends the turn.
Everyone gets one call for the entire four-chapter run. Normal events and
upkeep still follow, so check the rent date before giving up a shift.

The [playtest package](PLAYTEST.md) includes `11-call-home-dovaryn` for
trying the choice between calling home and sitting a midterm.

## Opening and controls

The opening introduces arrival at Gare Centrale, the temporary couch, the housing
goal and a concrete first sequence: roll, inspect, travel. Enter/Space or the named
button advances the dialogue; Back revisits a page. The dialogue blocks gameplay
and map controls without advancing the clock. Save/resume keeps the current page.
The Intro chip in the right panel reopens it without restarting the run.

Dice tumble through faces, then show the actual result and calculation. Movement
uses a d6. The optional opening battle roll uses a d4, and correct exam answers
use a d20. Help cards do not roll. Animation consumes no rules RNG. Gameplay and map input are blocked for the
short roll presentation. Click or press Enter/Space to reveal the result early, then
again to continue. Cards ease between hover, lifted and modifier poses,
reflow after hand changes, enter from below, and shrink away when played.

## Content and storage

- `assets/data/nationalities.json`: fictional names, funding, barriers and decks.
- `assets/dialogue/arrival.json`: speaker, title, body and Continue label per page.
- `crates/ht_core/src/game/campaign.rs`: profile selection and starting conditions.
- `crates/ht_gui/src/story.rs`: dialogue presentation through the existing Bevy UI.

These authored files are embedded at build time. Nationality data participates in
the save compatibility signature. Runs from builds before these rules need to be
restarted. This first linear dialogue uses JSON and does not add Yarn Spinner.
The [Yarn Spinner compatibility table](https://github.com/YarnSpinnerTool/YarnSpinner-Rust#version-table)
lists Bevy 0.20 support, leaving that option open for future branching dialogue.

Local unlocks are written atomically beside the selected save slot, with its
extension replaced by `progress.json` (normally `run.progress.json`). They survive
new runs and loading an older save. A failed/corrupt progress file is reported and
never silently replaced. Open New game to retry a failed unlock write. An imported
win for a locked nationality cannot skip a preceding graduation. Developer/bot
runs without a nationality do not unlock the campaign.

Prepared player scenarios include `09-arrival-avelune`; other existing fixtures
remain baseline navigation/regression scenarios. None are claimed as completed
human sessions. Resource forecasting remains out of scope.

Dice use bevelled **3D meshes**. A cube handles movement (d6), a tetrahedron
handles the opening battle roll (d4) and an icosahedron handles exam rolls (d20).
The generator also supports octahedra (d8) and dodecahedra (d12). Face numbers are antialiased textures made from
the bundled font. On the cube and icosahedron, opposite faces sum to the
number of sides plus one. Six and nine are underlined.

A dedicated perspective camera renders the die with lighting and a shadowed floor
into the dialog's live viewport. The die tumbles on three axes and settles with
the actual result uppermost, outlined in gold. This is a deterministic presentation of the rules
result, not a second physics-based random roll. Geometry/materials/number atlases
are cached at startup; the dice camera is inactive between rolls. The city has its
own camera marker so map picking, labels, minimap and weather ignore this view.

Later chapter beats and the first encounter/defence are authored in
`assets/dialogue/moments.json`. They are acknowledged once per campaign and saved
with the run. Arrival replay leaves those acknowledgements intact.

## Test full campaigns

From the repository root, run the same seeds for every course and country
with each country’s starting grant and support cards.

```sh
cargo run --release -p ht_core --example sim -- --courses 100 normal
```

This runs 100 games for each course and country pair. Each row shows the
share of runs that reach the final exam, graduate, burn out or hit the
deadline. The exam column includes graduates. Other runs can end when the
student runs out of money or gets expelled. The bot chooses routes and drafts, plays
through the [university timetable](CARDS.md#university-timetable) and attempts
the exam.

For individual encounters, use the [practice simulator](crates/ht_battle_view/README.md#compare-battle-seasons).
It deals the standard course deck and the opening perk for the selected chapter.
