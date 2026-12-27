# Battle assets and rules

See [the card guide](../../CARDS.md) for action costs, examples and combo timing.

The game loads student and enemy moves from `assets/data/cards.json` and `enemy_cards.json`. The `battle` object accepts a power from 1 to 20 and a kind from the following table.

| Data kind | On screen |
| --- | --- |
| attack | Strike |
| defense | Guard |
| expose | Expose |
| cash_in | Cash In |
| double_strike | Double |
| web_search | Rush |
| power_trip | Grit |

The engine in `ht_battle` resolves either side and simulates the plan for the HP forecast. Enemy allowances still use a D4 each round. Player allowances reset to three each round. The opening choice, shields, growth, weakness and combo bonuses are part of the campaign save. Rolling, playing a card or passing closes the opening choice.

The campaign draws up to `encounter_refill` from the world deck and prepares a response from the enemy's five-card hand. Routes uses a five-card student hand and draws the opposing plan directly from the opponent's pile. Both hosts use the [same planner](../../crates/ht_core/src/game/tactics.rs). When both cards of an opponent’s signature pair are available and the D4 allows two moves, the planner puts them together. A spare Guard can follow the landlord’s Cash In to protect the next turn. From round two, each opponent prioritizes cards using the public state at the deal. Planning uses no additional draws or dice rolls. The reply order stays fixed through play, rehearsal and reload. The engine snapshots first-hit bonuses before the old shield and Rush expire, so an enemy cannot fund a U-turn with a Guard in the same reply. World Help and movement effects are separate.

Schmit and the housing councillor meet you in Grund. [The stage selector](../../crates/ht_gui/src/battle_view.rs) assigns the other fights to the classroom, empty flat, café, market, street or office. F8 freezes the market snow and Grund reflections. The memory exam retains its own jury and campus. The campaign buttons are configured by `actions.json`. Combat legality lives in Rust.

The student is repainted in the colours the player chose; [GARMENTS.md](../../GARMENTS.md) explains how to add clothes and hair.

The student and all eighteen card opponents use transparent nine-pose sheets. Their source rectangles and foot positions are in [frames.rs](../../crates/ht_gui/src/battle_poses/frames.rs). The proctor and supervisor use one sheet. The five sheets in `cards/` are 1536 × 1024 with three columns and five rows. Assign each new student card ID a unique sheet and cell in [battle_art.rs](../../crates/ht_gui/src/battle_art.rs). Custom cards without a mapping get an illustration for their move type. See [the student, Schmit and cards](showcase-prompts.md) and [the other opponents](opponent-prompts.md) for all sheets and generation prompts.

Run the game with the regenerated `04-encounter-normal` fixture described in [PLAYTEST.md](../../PLAYTEST.md) to inspect the campaign battle.

## Combo effects

The [pixel effects](../../crates/ht_gui/src/battle_fx/combos.rs) follow the
played cards in every course. Each file spent on Appeal sends a document
toward the opponent. A hit that gets through the shield drops a stack at
their feet. Espresso gives each attack a trail until the end of the turn,
including both contacts of a Double if the opponent survives the first.
Recover clears debt and keeps the trail. Each newly recruited classmate
steps onto the stage when the card resolves. Rally sends one wave per
classmate. Rehearsal leaves the stage unchanged.

## Critical health

At 25% of maximum composure or less, a standing student switches to
[an exhausted resting pose](characters/student-exhausted.png). A warm tint
and stepped red edges sit behind the HUD. The warning uses resolved HP at
each hit. Changing a preview alone cannot trigger it. A lethal reply is
marked separately in the plan even at higher HP.

When a shield absorbs an entire enemy attack that would have defeated the
student, the binder deflects the projectile. A double strike waits for its
second hit before celebrating. The rebound is cosmetic and deals no damage.
Reduced motion keeps the guard pose and caption and skips the hit pause
and projectile animation.

## Battle audio

The game loads 19 stereo Ogg Vorbis files from `sounds/`. F7 toggles combat audio independently of reduced motion. [The cue scheduler](../../crates/ht_gui/src/battle_sound.rs) follows the recorded actions. Enemy strikes use the same prop as the animation. The cash coin leaves at 130 ms, other projectiles at 95 ms. Contacts land at 310 ms and 460 ms. A finisher rings just after the first damaging hit. The final sting starts 300 ms after the last contact.

The heartbeat uses three short samples of the same double beat when the
student enters critical health or takes more damage there. It waits for the
action sequence to finish, pauses in the options menu and respects F7.
F8 keeps the red edges static.

### Recreate the mix

The effects were rendered locally with [Stable Audio 3 Small SFX](https://huggingface.co/thepatch/stable-audio-3-small-sfx-GGUF) and the CPU build of [sa3.cpp](https://github.com/betweentwomidnights/sa3.cpp/tree/37b91ddc7416b127111f313593347da5ddd6fffa). Playing the game requires only the Ogg files. To reproduce the recordings, use that revision of the runner, Python with NumPy and SciPy, and FFmpeg with libvorbis. The following commands assume the source is checked out at `target/battle-review/sa3-source`. The models script downloads the weights.

```sh
work=target/battle-review
cmake -S "$work/sa3-source" -B "$work/sa3-build" -DCMAKE_BUILD_TYPE=Release -DSA3_CUDA=OFF
cmake --build "$work/sa3-build" --target sa3-generate -j 4
bash "$work/sa3-source/models.sh" --variant small-sfx --encoding q8_0 --t5-encoding q8_0 --ae-encoding f16 --out "$PWD/$work/sa3-models"
python3 tools/battle_sounds.py --render
```

[The mix script](../../tools/battle_sounds.py) keeps raw takes under `target/battle-review/foley` and writes audition copies to `target/battle-review/mix`. Override the locations with `--runner`, `--models`, `--takes` and `--out`. Only missing takes are rendered. If you change a prompt, use a fresh take directory or a new seed. Check the edit points by ear after changing the renderer, seed or prompt. To install an approved mix from cached takes, run `python3 tools/battle_sounds.py --out assets/battle/sounds`.
