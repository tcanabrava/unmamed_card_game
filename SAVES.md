# Save and resume

The GUI has one explicit save slot. **Save [F5]** records the run; **Resume [F9]**
opens the Resume screen and **Resume** confirms loading it. Back retains
the active run. There is no autosave: starting a new game leaves the previous slot
available until you explicitly save the new run.

The default file is `$XDG_STATE_HOME/hostile-takeover/run.json`, or
`$HOME/.local/state/hostile-takeover/run.json` when XDG_STATE_HOME is unset.
Override it with `--save-file FILE`. To resume directly:

```sh
RUSTC_WRAPPER= cargo run --release --offline -- --resume --save-file target/my-run.json
# Supply the same --data DIR if the save uses custom game data.
```

A save includes the complete game state: RNG, draw/discard piles, enemies, police,
laws, memories, phase, encounter intent/deck/roll and final-exam questions. It also
retains the selected difficulty and walking/transit mode, explored terrain across
cities, camera position/zoom, inspected destination, finder filter/page, lifted
card, selected modifiers and GUI history. The save contains references and state,
not a duplicate copy of the large map data.

Resuming restores the RNG rather than restarting from the initial seed. Repeating
the same action after reloading therefore produces the same next roll, card and
outcome. The core tests exercise all phases and compare continued runs exactly.
The final-exam sentinel map index resolves to the last chapter for GUI rendering.

The versioned format carries a BLAKE3 signature of canonical loaded game data.
The loader checks the difficulty, data signature, embedded map availability, state
references/indices, view values, fog dimensions and map keys before replacing any
active state. Changed rules, maps or data presets require a new run (or the matching
older data/build). Save format/rules changes must receive an appropriate version
change; compatibility is deliberately conservative. Version 12 added what
people think of clothes; version 11 saves still load. Version 11 added the
student's look; version 10 saves still load, as the first student. Version 10 added
pairs; version 9 saves still load. Version 9 added injuries; version 8 saves still load, unhurt. Version 8 added bosses; version 7 saves still load. Version 7 added street fights; version 6 saves still load. Version 6 added card rarity; version 5
saves still load. Version 5 added stores and
debt: version 4 saves still load, with no debt and freshly stocked stores.

Writes use a sibling temporary file, flush/sync it, then rename it into place.
Failed writes retain the previous slot. Saved input is size-limited; malformed
state, incompatible data and invalid fog/view records produce an error while the
active run remains intact. A failed `--resume` opens an error dialog rather than
silently proceeding as if loading succeeded.

The UI is manual-save only. The core `GameSave` snapshot API is also available to
other frontends and testing tools; these GUI files wrap it with exploration/view
state. Do not treat raw core snapshots as GUI save files.

Campaign saves also preserve fictional nationality and the current arrival-dialogue
page. Unlocks live separately beside the slot (`run.progress.json` by default), so
loading an older run does not erase them. Changed nationality rules participate in
compatibility checks; start a new run after upgrading from a pre-campaign build.
See [CAMPAIGN.md](CAMPAIGN.md).

Peek-card grants are included in the core snapshot. They reveal only the saved
prefix of the draw pile and expire on the next draw; merely browsing a pile does
not consume them. The new card/deck data requires a fresh run or regenerated
fixtures after this build. Campaign unlocks remain intact in their separate file.

Chapter and first-encounter story acknowledgements are also saved. This field is
additive: existing saves from the current card-data version remain compatible and
default to no story moments acknowledged. Acknowledging dialogue changes neither
the round nor the player's hand.

The 72-card expansion changes card and enemy data, so saves from the preceding
catalog fail the data-signature check. Begin a new run to use the expanded pool.
The separate campaign-unlock file remains compatible. Regenerate developer
fixtures rather than editing old save signatures.
