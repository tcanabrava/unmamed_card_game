# Discourse battles

Both sides play Attack, Defense, Power-Trip and Web Search cards using the same
arithmetic in the game-agnostic `ht_battle` crate. There are no elemental symbols,
counter matchups, accuracy rolls or automatic blocks from unrelated cards.

At the start of a battle round, the opponent rolls D4 and prepares a visible
response from its hand. The player rolls a 3D D4 for their own allowance, then
plays cards individually in any order. Each card costs one allowance. Unused
allowance is lost when ending the turn. The opponent then executes its planned
cards; the player can prepare defense before committing to that response.

- Attack removes composure equal to card power plus permanent and temporary
  attack bonuses, reduced by the defender's remaining shield. Damage consumes
  shield first and is clamped to actual remaining composure.
- Defense adds shield until the next opposing turn has finished. It does not
  stack indefinitely across turns.
- Power-Trip adds attack growth. A +1 card grants +1 permanent attack power at
  the beginning of every subsequent battle round; several cards stack.
- Web Search adds temporary attack power for the rest of the current turn.

An attack reaching zero enemy composure wins immediately. Zero player composure
loses. Leaving a battle resets battle-only modifiers; the normal game rewards,
loss penalties and world-turn flow still apply. The final thesis defense remains
a separate memory-based d20 event.

## Data

Each entry in `assets/data/cards.json` and `enemy_cards.json` has:

```json
"battle": { "kind": "attack", "power": 3 }
```

Kinds are `attack`, `defense`, `power_trip`, `web_search`; power is 1–20.
Enemy `deck` arrays in `enemies.json` refer to enemy card IDs; repeated IDs are
multiple copies. Stronger opponents carry more powerful cards. `resolve` is the
starting enemy composure. The legacy enemy `patience` field is no longer used;
`config.json` sets `battle_composure` for the player.

The player's normal draw/discard pile supplies their hand, refilled to
`encounter_refill` at each battle round. The opponent has its own serialized
hand and recyclable draw/discard pile, refilling to five. Neither side creates
extra card copies. The enemy plan orders modifiers before its strongest attack.

Student `kind`/`good` and bus bonuses describe world utility. Older
roll/counter fields are accepted for data loading but are not combat rules. In battle only
`battle` is used. Outside battles, Help/movement utility continues to use the
normal world rules. System roll spoilers no longer affect discourse attacks.

`assets/battle/actions.json` configures host controls (`roll`, `play_selected`,
`pass` meaning end turn, `flee`). It does not change card arithmetic.

Battle saves are version 2 and include hands, draw/discard order, visible enemy
plan, modifiers and allowances. Old save versions/content signatures are rejected.
Animation feedback is transient and never consumes the gameplay RNG.

The generic screen storyboard can be launched with the command in
`crates/ht_battle_view/README.md`. Real gameplay can be exercised with the
existing prepared `04-encounter-normal` GUI save fixture.
