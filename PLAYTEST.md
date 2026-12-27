# Player-test package

**Human sessions completed: 0.** This package prepares repeatable scenarios and
checks that they load. It does not claim that players have tested the game or that
usability/balance has passed. Resource forecasting is intentionally out of scope.

## Prepare and launch

```sh
RUSTC_WRAPPER= cargo build --release --offline
./target/release/hostile_takeover --prepare-playtests target/playtests
# Work on a copy: F5 overwrites the chosen save slot.
cp target/playtests/fixtures/01-discovery-normal.json target/playtests/session.json
./target/release/hostile_takeover --save-file target/playtests/session.json --resume
```

The preparer uses the real save/resume loader to verify every scenario, including
that the first resumed frame will not reset its fog. `manifest.json` records seeds,
difficulty, pre-charted/accelerated flags, automatic load checks and **pending**
human status. Rebuilding changed map/rule data requires regenerating the fixtures.
Regeneration overwrites fixture files; keep working saves and completed reports
outside the fixtures directory.

## Tasks

| Fixture | Ask the player to do | Record |
| --- | --- | --- |
| 11 call home, Dovaryn | Explain the burnout countdown and the choice between the midterm and calling home. Try the call, then reload and try the midterm. | Whether the recovery target, lost turn and one-call limit are clear. |
| 09 arrival, Avelune | Say aloud what you would do next, at every step until the first fight. Read the opening; describe the housing goal and first action. Save halfway through the dialogue and resume. Check the next nationality is locked. | Whether the premise, fictional countries and unequal starting conditions are understood; page restoration; unintended game actions. |
| 01 discovery, Normal | Find yourself without help; inspect Place de Paris; describe its purpose, route and cost; confirm travel; return with Find me/minimap. | Time to locate player; accidental moves; whether fog behaviour and building/scenery distinction are understood. |
| 02 transit, Normal | Compare Walk with Walk + transit to Auchan. Explain gold/cyan legs, boardings and point costs. Choose a mode and travel. | Which mode they choose and why; unclear stop/transfer information; any implausible path. |
| 03 resume, Hard | Note difficulty, funds, position, fog and lifted card. F5; perform an action; F9 and confirm resume. Compare before/after. | Whether the restored state is clear; any missing state; accidental replacement. |
| 04 encounter, Normal | Identify the enemy and intent; lift a card/modifier; save; play; reload and repeat the same choice. | Readability, threat recognition, card-selection restoration and matching roll/outcome. |
| 05 entrances, Normal | Inspect Gare's mapped entrance, then an estimated-access building. Describe the difference and point to the selected building/access marker. | Whether provenance is understood; questionable connectors, mismatched footprints or confusing markers. |
| 06 final exam | Save before an answer; answer; reload; repeat. Finish or fail the exam and start/cancel a new run. | Quiz/roll continuity, usable controls, endgame rendering and whether restart/resume are distinct. |
| 13 chapter reward, Law | Inspect all three cards. Identify which ones suit Law, predict where a chosen card will go and keep one. | Whether browsing was safe, the course match was clear and the expected card arrived. |
| 07 / 08 discovery, Easy / Hard | Repeat the opening task and play 10 turns, comparing the resource values and density with Normal. | Clarity, perceived pressure, available services, frustration and reasons for stopping. |

Transit/entrance fixtures are deliberately pre-charted so the geometry can be
reviewed. The final-exam and chapter-reward fixtures accelerate stats and
chapter progression to exercise those screens. Other starts use real rolls and normal rules. These fixtures
must not be counted as normal campaign win-rate observations.

## Session protocol

Start with players who have not seen the implementation. Use a mix of local-map
familiarity and game experience. Let them think aloud; do not point out buttons
until they ask. Record assistance, confusion and accidental actions, not just
completion. Rotate Easy/Normal/Hard order between players to reduce learning bias.
Repeat at the player's usual window size and after resizing to a smaller window.

Copy `playtests/results-template.json` for each participant. Use a pseudonym; no
personal identifying data is needed. Keep unperformed checks as null/pending.
For bugs, include the scenario ID, seed, display size, action sequence, screenshot
and a copy of the working save. A result is a human observation only after someone
actually performs the task.

Review recurring confusion and failed critical tasks before calling this tested
with players. Suggested release gates: players can identify themselves and choose
a destination without accidental travel; explain movement and transit costs;
distinguish estimated access; and save/resume an encounter or exam without losing
state. Numerical human success-rate targets require actual sessions and are not
invented here. Bot comparisons remain in `BALANCE.md`.

`10-peek-avelune` is a real opening hand in which Flash Last Year’s Scars has been played.
Use it to check the next-three-card browser, discard inspection, save/resume of the
peek grant and its expiry after a draw. Compare with an ordinary opening, where the
draw pile must stay hidden. Test centred-card inspection while all other hand cards
and both stacks remain accessible. These are prepared scenarios, not human results.

`12-map-cards-law` starts with all five cards playable before the first roll.
Play **Time the Last Escape** and **Index Their Sins**. Check that the die
shows a combined +3 until you roll. Before rolling, try **Flash Last Year’s
Scars** and inspect Draw. Verify the three numbered cards are in draw order.
Press Tab to inspect Discard, then Escape to return. Play the two remaining
cards to check cash and Social feedback. Open Discard again and use Home,
End and the arrow keys to inspect all five cards. Repeat with F8 enabled.

`13-chapter-reward-law` opens at the first chapter exit with three choices.
Click a card twice, then press 1, 2 and 3. Each input should only change the
preview. **Read the Fine Print Back** and **Index Their Sins** should both
have a Law strip. Confirm one with Enter, then check the next chapter's hand.
Repeat from the fixture with the gold button.

```sh
./target/release/hostile_takeover --prepare-playtests target/playtests
cp target/playtests/fixtures/13-chapter-reward-law.json target/playtests/reward-session.json
./target/release/hostile_takeover --resume --save-file target/playtests/reward-session.json
```

`14-bookshop-normal` and `15-recycling-normal` start at a store. Hover the
place first: the tooltip lists what is on sale. Open the store, browse with
the arrow keys, confirm with Enter and leave with Escape. The round's action
must still be available afterwards, and a third deal in one round is refused.

`16-clothes-normal` starts at a clothes shop: hover the place, open its menu and
compare the outfits. Buying one changes the student at once and must not end
the round. `17-impression-good-normal` and `18-impression-bad-normal` open a
fight with the Landlord, who likes the suit and not the sweater: ask why
somebody already has 5 shield.
