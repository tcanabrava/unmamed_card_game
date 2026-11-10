# Hostile Takeover — Game Plan

A single-player card + dice game. Based on a two-team board game made for the
University of Luxembourg: **The Student** vs **The System**.

In this version you play the Student. **The System** is an AI opponent that
follows the same rules: it has a deck, it moves pawns (police, politicians) on
the map, and it plays cards against you.

The Student has just arrived from a third-world country in an expensive city
(Luxembourg first; Munich and London are possible later). They have one
academic year to get from arrival to their Master's dissertation without going
broke, getting expelled or burning out.

> Values marked **[tune]** are starting guesses. They live in `config.json`, not in the code.

---

## 1. Core concepts

| Term | Meaning |
|---|---|
| **Round** | One student turn plus one System turn (see §3). |
| **Season** | 10 rounds. Summer → Autumn → Winter → Spring. The clock never stops. |
| **Map / Level** | One city map per season, each with its own **objective**. |
| **Deadline** | 50 rounds total **[tune]**: 40 for the seasons plus 10 extra. Run out and the Student gives up. |
| **Final Exam** | Unlocked by clearing all 4 maps. A boss encounter: the dissertation defence. |

### Falling behind
The season clock and the map are separate. If Winter starts while you are still
on the Autumn map, you **stay on the Autumn map, with Winter rules applied**
(heating costs, worse buses). Being slow makes everything harder, which is the
point.

---

## 2. Student stats

| Stat | Range | Start | Notes |
|---|---|---|---|
| **Money** (€) | 0+ | 800 **[tune]** | Rent is due every 5 rounds **[tune]**. |
| **Grades** | 0–20 | 12 | The Luxembourg/French 0–20 scale. 10 is a pass. |
| **Social** | 0–10 | 5 | |
| **ECTS** | 0–60 | 0 | Progress points. Earned at University nodes. |
| **Housing** | tier | Couch | Street < Squat < Couch < Room < Residence |

### Failure states
- **Money hits 0:** you are **evicted** and drop one housing tier. Lower tiers
  have cheaper rent but penalties (Squat: police can raid you; Street: −1
  Social per round, draw no cards). Money hits 0 **while on Street** →
  *Broke* ending.
- **Grades ≤ 4** **[tune]** → expelled → *Expelled* ending.
- **Social = 0** → **Depressed**. Your bus roll is halved (rounded up), so
  everything takes longer. Depression ends at Social ≥ 3. Depressed for 10
  rounds in a row → *Burnout* ending.
- **Round > Deadline** → *Gave Up* ending.

---

## 3. A round

### Student turn
1. **Upkeep:** draw 1 card (none if your hand is at the maximum). Pay rent if
   it is due. Apply season and housing effects.
2. **Bus:** roll **1d6** = how many nodes you can travel (bus in Luxembourg is
   free, just never on time). Before rolling you may play movement cards
   (e.g. *Borrowed a Vel'OH!* +2).
3. **Move** up to that many steps along the edges. Stop on a node.
4. **Node action:** if an enemy is on the node, fight it (§4). Otherwise do
   what the node offers (§5).

### System turn
1. The System draws **1 System card** and plays it. These are events like
   *Rent Index Adjustment*, *Bus Strike*, *Tram Works on Avenue de la Liberté*.
2. **Pawns move.** **Police** moves 1d3 **[tune]** toward the Student; if it
   reaches the Student's node, an encounter starts. After any police encounter
   they go back to the station and wait 3 rounds **[tune]**. **The Politician** wanders randomly;
   the node it stops on gets a **new law** for 5 rounds (e.g. "Residence rents
   +20%", "Loitering banned").
3. The System refills its **modifier hand** by 1 card (max 3).

---

## 4. Encounters

Every fight is a turn-based conversation. You play arguments, excuses and
tricks instead of attacks.

- The enemy has **Resolve** (its "HP", 2–5) and **Patience** (the maximum
  number of exchanges before you lose).
- Your HP is your stats. Losing exchanges costs Money, Grades or Social.
- When an encounter starts you **draw back up to 5 cards** **[tune]** ("you
  gather your thoughts"), so a fight never starts with an empty hand.

### One exchange
1. **Enemy reveals its intent:** the top card of its deck, e.g. *"You Are
   Late"* (if not blocked: −2 Grades).
2. **The Student responds** with one of:
   - an **Action card** plus up to 2 **Modifier cards**,
   - a **Help card** (always gives the good outcome, no roll),
   - **Pass** (the intent hits you),
   - **Flee** (the intent hits you, the encounter ends, and you go back to
     the previous node).
3. **Roll 1d20 + modifiers** against the card's **Difficulty** (1–20).
   - If the card **counters** the intent (e.g. *"The Bus Was Cancelled"* vs
     *"You Are Late"*), add **+5**.
   - A natural 20 always succeeds. A natural 1 always fails.
4. **The System may play one modifier.** AI rule: it plays the *smallest*
   modifier from its hand that turns your success into a failure. Otherwise
   it holds.
5. **Result:**
   - **Success** → the card's **good** outcome happens (usually lowers enemy
     Resolve) and the intent is blocked.
   - **Failure** → the card's **bad** outcome happens **and** the intent hits you.
6. Patience −1.

**Win** (Resolve = 0): the enemy's `win` rewards plus 1 random card from its
reward pool. A **memory** is recorded (§7).
**Lose** (Patience = 0): the enemy's `lose` effects apply.

---

## 5. Nodes

| Type | Action | Typical enemy |
|---|---|---|
| **University** (Belval, Kirchberg, Limpertsberg) | Attend class → ECTS / Grades | Bad Professor, Sabotaging Colleague |
| **Residence / Room** | Try to rent → better housing tier | Landlord, Agency ("3 months deposit + fee") |
| **Abandoned Building** | Squat → Squat tier, no rent | Police |
| **Restaurant / Supermarket** | Eat, work a shift, or steal food | Expensive Waiter, Security Guard |
| **Bar / Social** | Social + | Aggressive Drunk, Mean Girl |
| **Job** (Kirchberg banks, Cloche d'Or) | Money +, Grades − | Manager |
| **Transport hub** (Gare, Pfaffenthal lift) | Next bus roll +2 | — |
| **Border town** (Thionville, Arlon, Trier) | Cheap housing, far away | Border control, Commute |
| **Home** (your current housing) | Rest: draw 2 cards, Social +1 | — |

Enemies on nodes come from the map JSON (fixed) or are spawned by System cards.

---

## 6. Cards

### Student cards
| Kind | Rule |
|---|---|
| **Action** | Has a Difficulty, a good and a bad outcome, and an optional `counters` list. |
| **Help** | No roll and no bad outcome. Rare. |
| **Modifier** | No outcome. Changes a roll (+1 to +5). Some are also movement modifiers. |

- **Hand:** start with 5, maximum 10.
- **Draw:** 1 per round at Upkeep. +2 when resting at Home.
- **Used cards** go to the discard pile. When the draw pile is empty, shuffle
  the discard pile to make a new one.
- **Empty hand during an encounter:** you can only Pass or Flee.
- **New cards:** 1 random card per encounter won, plus **choose 1 of 3** when
  you clear a map.
- **Starting deck (12)** **[tune]**: 6 basic Actions (*Polite Excuse*,
  *Pretend Not to Speak French*, *Show Student Card*, *Ask Nicely*,
  *Bureaucratic Form*, *Cry a Little*), 1 counter (*The Bus Was Cancelled*),
  3 Modifiers (+2, +2, +3), 2 Help cards (*Mom Sent Money*,
  *Portuguese Café Owner Likes You*).

### Enemy cards (intents)
Text plus the effects that apply if the intent hits you. Each enemy has a small
deck of them.

### System cards
- **Events**, played on the System turn. Global, or targeting a node or pawn.
- **Modifiers**, held in the System's hand (max 3) and used during encounters.

---

## 7. Final Exam — Master's Dissertation

During the run, every important event (encounter won or lost, eviction, new
law, and so on) writes a **memory** to the event log. Each memory has an id
and a short line of text from the JSON.

The Final Exam is an encounter against **The Jury** (Resolve 5, Patience 7):
- Each exchange the Jury **asks about something that happened in your run**,
  e.g. *"What did Prof. Schmit say when you arrived at 8:47?"*
- You choose the answer from **3 memory cards**: 1 real and 2 made up. *If you
  remember everything, you win.*
- Right answer → roll 1d20 + (Grades − 10) against 10. Success = Resolve −1.
- Wrong answer → automatic failure.

Win = the *Graduated* ending, which is also dark: *"…and now pays €2,400 for a
studio in Bonnevoie."*

---

## 8. Seasons

| Season | Map objective | Rules |
|---|---|---|
| **Summer** (arrival) | Get housing at **Room** tier or better | Tourist prices (restaurants ×1.5), empty campus, more Politician activity |
| **Autumn** | Earn **20 ECTS** | Rent goes up when contracts renew. Classes start. |
| **Winter** | Earn **20 ECTS** more | Heating: rent +30%. Bus roll −1. *Late* intents +2 effect. |
| **Spring** | Earn **20 ECTS** more | Exam stress: −1 Social every 3 rounds. Better Social nodes. |

When a map's objective is met, its **exit node** unlocks (e.g. *Gare Centrale*).
Reaching it loads the next map.

Graphics: each season has its own palette and tileset. If you're behind, the
map keeps its own art but gets the current season's weather overlay (snow on
the Autumn map, and so on).

---

## 9. Endings

`endings.json` has a pool of jokes for each kind of loss. One is picked at random.

- **Broke:** "…and is now living under the red bridge (Pont Grande-Duchesse Charlotte) in Pfaffenthal."
- **Gave Up:** "…became a hipster and now sells overpriced coffee to other students."
- **Expelled:** "…went home, and now tells everyone Luxembourg is 'basically a big bank with trees'."
- **Burnout:** "…moved to Thionville and commutes 3 hours a day to a job they hate. Like everyone else."
- **Graduated:** see §7.

---

## 10. Luxembourg material

- The University of Luxembourg is mostly in **Belval (Esch-sur-Alzette)**.
  Commuting from the city is part of the game.
- **Public transport has been free since 2020.** Running joke: *"The bus is
  free. The room costs a kidney."*
- Places: Gare, Kirchberg (banks/EU), Grund, Pfaffenthal (and its lift),
  Bonnevoie, Limpertsberg, Cloche d'Or, Belval, plus the border towns.
- Languages: Luxembourgish, French and German are official, and you'll also
  hear English and Portuguese everywhere. A good source of jokes and of cards
  (*Pretend Not to Speak French*).
- Humour: **dark**. The player should feel how hard it is to be a poor
  student in a rich city.

---

## 11. Data (JSON)

Everything you'd want to extend is data. Ids are stable `snake_case` strings
and refer to each other. Files are validated at startup (unknown ids, missing
fields), with errors that say which file and which id. Use Bevy asset
hot-reload during development.

```
assets/data/
  config.json          # balance numbers marked [tune]
  cards.json           # student cards
  enemy_cards.json     # enemy intents
  system_cards.json    # System events and modifiers
  enemies.json
  laws.json            # what the Politician can pass
  node_types.json      # what you can do at each kind of node
  seasons.json
  endings.json
  maps/summer.json, autumn.json, winter.json, spring.json
```

Effects use one shared format everywhere: `{"type": "money", "amount": -50}`.
Types: `money`, `grades`, `social`, `ects`, `housing`, `resolve`, `draw`,
`movement`, `move_to`, `spawn_enemy`, `set_law`.

**Card**
```json
{
  "id": "bus_cancelled",
  "kind": "action",
  "name": "The Bus Was Cancelled",
  "text": "It was free. It was also imaginary.",
  "difficulty": 9,
  "counters": ["you_are_late"],
  "good": { "text": "The professor sighs. He took the 16 too.", "effects": [{"type": "resolve", "amount": -2}] },
  "bad":  { "text": "\"Then take the earlier one.\"", "effects": [{"type": "grades", "amount": -1}] }
}
```

**Enemy**
```json
{
  "id": "bad_professor",
  "name": "Prof. Dr. Dr. Schmit",
  "resolve": 3,
  "patience": 4,
  "deck": ["you_are_late", "attendance_mandatory", "read_my_book"],
  "win":  [{"type": "ects", "amount": 5}, {"type": "grades", "amount": 1}],
  "lose": [{"type": "grades", "amount": -2}],
  "rewards": ["bus_cancelled", "office_hours"],
  "memory": "Prof. Schmit stopped the lecture to point out you were late."
}
```

**Map**
```json
{
  "id": "autumn",
  "start": "gare",
  "exit": "gare",
  "objective": [{"type": "ects", "at_least": 20}],
  "nodes": [
    { "id": "gare", "name": "Gare Centrale", "type": "hub", "pos": [400, 300] },
    { "id": "belval", "name": "Belval Campus", "type": "university", "pos": [380, 600], "enemy": "bad_professor" }
  ],
  "edges": [["gare", "belval"], ["gare", "kirchberg"]]
}
```

**Ending**
```json
{ "id": "broke_red_bridge", "cause": "broke", "text": "…and is now living under the red bridge in Pfaffenthal." }
```

### Translations
For now, game text is English and lives in the JSON. Note: `bevy_yarnspinner`
only translates `.yarn` dialogue files, not JSON. Options for later:
(a) use Yarn for the longer encounter dialogue and keep only the mechanics in
JSON, or (b) put string ids in the JSON and use a localisation crate (e.g.
Fluent). Check Bevy 0.20 support before choosing. Not needed for the MVP.

---

## 12. Presentation

- **During a run, the only view is the map.** Hand, HUD, encounters and dice
  are overlays on top of it:
  - HUD (top): Money, Grades, Social, ECTS, Housing, Round / Deadline, Season.
  - Hand (bottom).
  - Encounters: a panel over the node, the enemy's intent card, the d20 roll.
  - System turn: pawns move on the map, the event card flips in a corner.
- Separate screens only outside a run: main menu, season transition card,
  ending screen.

### Cards look and behave like playing cards ✅
- **Size of a real playing card** (poker size, 63 × 88 mm, ratio 5:7),
  about 240 × 336 px at normal screen density.
- **The hand is a fan (an arc)** at the bottom of the screen. Each card N+1
  partly covers card N, and the cards tilt outward like a fan held in a hand.
  Only the top part of each card shows while idle.
- **Hovering** a card lifts it a little so you can peek.
- **Selecting** a card (first click) lifts it out of the fan, straight and
  fully visible and legible, on top of the others. Clicking it again plays
  it. Right-click or `Esc` puts it back.
- Modifiers selected for a roll stay lifted with a gold border until the
  action card is played.
- Card face like a playing card: light face, rounded corners, a corner index
  (difficulty or bonus) and a "suit" per kind (♠ Action, ♥ Help, ♦ Modifier).

### The city looks like a city ✅
- The graph is drawn on top of a **procedural SimCity-style terrain**
  (`ht_terrain`), generated from the city file at start-up (~0.5 s):
  the Alzette and Pétrusse in wooded valleys, roads along the graph edges
  (streets, bus avenues, tram, rail, bridges), city blocks where nodes are
  dense (old town, perimeter blocks with courtyards, glass towers, suburbs —
  style per district, grid rotated per district), parks, and the outskirts:
  fields with hedges and forests (Grünewald, Bambesch, Kockelscheuer).
- **Seasons change the terrain**: green summer, orange/brown autumn, snow
  in winter (roofs, fields, trees), blossom in spring.
- Why not OpenStreetMap tiles: OSM's tile usage policy forbids bulk or
  offline prefetching by apps, and a download would make the game depend on
  the network. The generator is offline, deterministic and seasonal.

### The map is big ✅
- The city map is much bigger than the screen, like the board game's map:
  **~200 street-level nodes** grouped into **~25 real neighbourhoods** of
  Luxembourg City (Gare, Bonnevoie, Hollerich, Gasperich, Cloche d'Or, Merl,
  Belair, Limpertsberg, Kirchberg, Pfaffenthal, Grund, Clausen, Neudorf,
  Cents, Hamm, Weimerskirch, Eich, Beggen, Rollingergrund, Cessange,
  Howald…), plus Belval, Esch and Thionville down the train line.
- Inside a neighbourhood nodes are close together (walking); neighbourhoods
  are linked by **bus links**, and the **tram line** (Gare – Hamilius –
  Pfaffenthal – Kirchberg) is an express route.
- Most nodes are plain streets; the named places (university, banks, bars,
  rooms, squats, the red bridge…) are the ones with actions.
- The camera **pans** (drag, WASD / arrow keys) and **zooms** (mouse wheel),
  and re-centres on the student at the start of each turn (`C`).
- The city graph lives in its own file (`assets/data/cities/luxembourg.json`,
  generated by `tools/gen_luxembourg.py`), shared by all season maps. A
  season map only says which city to use, plus its goal and starting
  enemies. Other cities (Munich, London) become new city files.
- Built: 282 nodes in 26 districts (~2800 × 4200 px), 414 edges (walk, bus,
  tram, train). Named places have labels; street names appear when zoomed
  in, and hovering any node shows a tooltip with its name, type and distance.

---

## 13. Tech

- **Architecture: a Cargo workspace of small crates** (details in
  `CODEMAP.md`): `ht_core` (rules, no Bevy), `ht_terrain` (terrain
  generator, no Bevy), `ht_text` (terminal), `ht_gui` (Bevy), and two thin
  binaries: `hostile_takeover` (window, `--text` for the terminal) and
  `hostile_takeover_text` (no Bevy at all). Crates build in parallel; modules
  stay under ~300 lines.
- Rust, Bevy 0.20, `serde` (derive) + `serde_json`. Random numbers come from
  a small built-in SplitMix64 generator (`ht_core/src/rng.rs`) instead of `rand`, so a
  seed (`--seed 1234`) gives the same run forever, even after dependency
  upgrades.
- **Always build with `--release`.** Debug builds of Bevy are far too slow
  and are not supported: `cargo build --release`, `cargo run --release`,
  `cargo test --release`, `cargo clippy --release`.
- Bevy is behind the `gui` cargo feature (on by default).
  `cargo run --release` opens the window; `cargo run --release -- --text`
  plays in the terminal; `cargo build --release --no-default-features` builds
  only `hostile_takeover_text`, without Bevy.
- The UI is rebuilt from the `Game` state after every action, so the game
  logic is the only source of truth. Clicks use Bevy's picking messages
  (`PointerPress`); `Button`/`Interaction` are deprecated in Bevy 0.20.
- Text uses the bundled DejaVu Sans (`assets/fonts/`, free licence included),
  because Bevy's built-in font has no `€`, curly quotes or symbols.
- Dev option: `--screenshot FILE [--bot-steps N]` lets the bot play N moves,
  saves a screenshot of the window and quits. Useful for checking the UI
  without clicking through it.
- Game rules (stats, deck, encounter, System AI) are plain Rust with no Bevy
  types, so they can be unit-tested and balanced headless (simulate 1000 runs).
  Bevy only handles rendering and input.
- Save/load: later. Since the rules are separate from Bevy, saving the state
  as JSON is easy.

---

## 14. Milestones

1. ✅ **Rules core (no graphics):** load JSON, stats, deck, d20 encounters, a
   text-mode run in the terminal. Content: Summer + Autumn maps (13 Luxembourg
   nodes), 24 student cards, 7 enemies, 18 System cards, 6 laws, then the Final
   Exam. Run it with `cargo run --release` (or
   `cargo run --release -- --auto --seed 5` to watch the bot play);
   `cargo test --release` checks the data and plays 600 bot games.
2. ✅ **MVP map view (Bevy):** the map is the only view, with overlays:
   HUD (top), hand (bottom), turn panel and log (right), and a panel over
   the map for encounters, the card draft, the Final Exam and the ending.
   Reachable stops light up when travelling; season colours and weather
   (summer motes, autumn leaves, winter snow, spring petals). Mouse and
   keyboard (`Space` roll, `1`–`9` options/answers, `P` pass, `F` flee,
   `N` new game). Still to come: dice/move animations and art.
3. All 4 seasons, falling behind, Politician and laws, season visuals.
   ✅ Done: four chapters (Summer: find a room; Autumn: 20 ECTS; Winter
   exams: 40 ECTS; Spring thesis: 60 ECTS, then the defence), the season
   clock and falling behind, Politician and laws, seasonal System events
   (`seasons` filter: snow chaos, heating bills, Christmas market, pollen,
   Easter closure, the supervisor's email), new enemies (Exam Proctor,
   Christmas Market Vendor, Thesis Supervisor), 8 new cards, new laws and
   endings, season colours, weather and terrain.
4. ✅ Final Exam and the memory log.
5. Balancing (headless sims), more cards and jokes, audio, save/load.
   In progress: a goal-directed bot (`ht_core::bot::smart_step`) and the
   `sim` example measure balance; a test guards it. Changes made from the
   numbers: the deposit is paid when you *win* a room (not on every failed
   viewing); landlord resolve 3; work costs your round and social life, not
   grades; rents 420 / 320 / 300; €150 from home every rent period; police
   1d2 with a 4-round cooldown; classes worth +8 ECTS and +2 grades, the
   library +3 ECTS; professor patience 5 and a lost class costs social, not
   grades; the MyGuichet deadline is a €20 late fee.
   Current numbers (2000 games, smart bot): 4% graduate, 7% reach the Final
   Exam, 99% find a room; endings spread over broke 17%, burnout 23%,
   expelled 35%, gave up 18%. The bot is a heuristic: a careful human
   should do better. Still to do: play-testing by hand, audio, save/load.
6. Later: translations, other cities as data packs (`assets/cities/munich/`).

---

## 15. Still open (decide while play-testing)

- **Balance:** a random bot never graduates (500 games: mostly Broke). Expected
  for random play, but check by hand whether a careful player can. A smarter
  bot for headless balancing is part of milestone 5.

- Do stats affect each other? (e.g. Job: Money + / Grades −; does low Social
  lower your rolls?)
- Exact numbers: starting money, rent, Difficulty spread, the Deadline.
- Do you have to roll the exact distance to reach the exit node, or is
  "up to" enough? (Currently "up to".)
