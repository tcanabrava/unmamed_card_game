# Battle art review · Grund

Practice match against Prof. Dr. Dr. Schmit, seed 1867, at 1440 × 900. The [local motion study](target/battle-review/index.html) compares the original capture with a proposed layout. It is a standalone storyboard in the local build directory. It uses real art and scripted results. Playback is slowed down for inspection. The notes below describe the original build and the design goals.

## Live implementation

Run `cargo run --release -p ht_battle_view --example mock_battle` to play the real encounter. The hand, projected health, intent summary, card-specific effects and impact timing now run in the practice binary, campaign and Routes. Hold F1 for intent details and press F8 to reduce motion. See the [practice controls and combo](crates/ht_battle_view/README.md) for a repeatable check.

The [effect layer](crates/ht_gui/src/battle_fx.rs) draws pixel props from the recorded moves. [Playback](crates/ht_gui/src/battle_feedback.rs) uses a 310 ms contact point and a second contact 150 ms later for Double. Ordinary moves take 530 ms. [Pose selection](crates/ht_gui/src/battle_poses.rs) gives the student and every card opponent nine poses, including idle gestures, guard, windup, throw, hit and outcome poses. The [shader](crates/ht_battle_view/src/hit_flash.wesl) samples the current drawing and highlights the silhouette on impact. [The other opponents](assets/battle/opponent-prompts.md) include a politician tangled in red tape and a landlord mourning his broken keys.

[Sound cues](crates/ht_gui/src/battle_sound.rs) use the same timeline. The [local sound mix](assets/battle/README.md#battle-audio) gives each receipt a separate tear and the first damaging hit of a combo a bell. Listen for Schmit’s textbook, the landlord’s keys, the waiter’s tray, the councillor’s red tape and the manager’s time clock. F7 toggles combat sounds.

Each of the 72 student cards has a [hand illustration](crates/ht_gui/src/battle_art.rs). See the [art sheets and prompts](assets/battle/showcase-prompts.md). A gold badge marks a boosted attack. The following combinations briefly darken the stage and show a named burst on the first hit that deals damage. They use the recorded combat results and give no extra damage.

| Name | Trigger |
| --- | --- |
| The Luxembourg Tax Loophole | Cash In spends at least three shield with at least three next-hit points. |
| Double Espresso | Both strikes of a Double resolve while Rush is active. |
| Weaponised Bureaucracy | Any other attack with at least three next-hit points. |

The remaining sections are the original design notes.

## Keep the confrontation

The yellow hoodie, extended coffee cup and professor’s accusing finger tell the joke before you read a word. Keep the wide space between them. The gap is where the joke can play out. Send an invoice, a citation or a €45 textbook across it. Let the student win a fight with paperwork.

The first thing I would fix is **how one card changes the next**. The first hand already has a good combo. With the current feedback, the player has to read several labels to discover it.

| Beat | What the player should see | Rules check |
| --- | --- | --- |
| Opening | Three solid pips. A striped section across most of the student’s health. Four separate enemy intents. | Student 12 HP, incoming 10. Schmit has 20 HP. |
| Cry in Triplicate | Three blue sheets snap into a shield. A gold pip lands on the attack card. | Incoming falls to 7. Invoice changes from 1 + 1 to 2 + 1. |
| Inhale Free Samples | A cancellation stamp hits Schmit. His first strike shrinks. Two more pips join the first. | His 6 and 4 become 4 and 4. Incoming falls to 5. Invoice shows 4 + 1. |
| Invoice the Insult | The first receipt carries all three gold pips. The second is plain. Give each a distinct sound and health tick. | Schmit goes 20 → 16 → 15. The shield stays up. |
| Schmit replies | Show his Grit seal and Expose stamp, then two textbook slams. The first tears through the paper. | Three blocked, one lost, then four lost. Student goes 12 → 11 → 7. |

A useful comparison is **Flash the Poverty Pass** in the third slot. The paper shield folds into a gold coin and leaves the student’s side. Schmit loses 8, but incoming jumps from 5 to 8. Preview that cost on focus. This is the most important reason to animate shield spending.

## Make the opening readable

- The practice banner and shortcuts take the top 96 pixels. Keep opponent switching and replay handy. Put the seed, internal ID and shortcut list in a collapsible practice strip.
- Hide the ten zero-value stats. Make each active effect a small badge with a shape, value and duration on focus. Keep actual HP visible and stripe the projected loss. Keep the numeric forecast too.
- Replace the intent paragraph with **Grit 1 › Expose 2 › Hit 6 › Hit 4**. Reveal the full joke and calculation on hover or keyboard focus. Read the name again at the moment of play. Two identical book titles still need two beats because weakness only affects the first.
- Keep all five card bottoms visible. Preserve the names, give each a small prop icon and one short effect line, and show calculated damage. Drop the five repeated action costs and repeated click instructions. Lift the focused card in place so the target and forecast remain visible.
- Put Risk D4 beside the three action pips. Show that it replaces the three with 1–4. On a roll, turn the die face into exactly that many lit pips. Close the offer after the first play or pass. Keep End turn prominent and put Flee in the secondary menu.
- Keep the centre clear during normal play. A short name above the actors and a number at contact are enough. Save the large panel for an actual outcome.

## Seven moves, seven readable shapes

Use a shared motion for each rule. Change the prop, pose and sound by card or opponent. A silhouette should remain identifiable in greyscale.

| Move | Motion and shader cue | What persists |
| --- | --- | --- |
| Strike | A punched bus ticket travels in a straight line. One ivory edge flash and a short directional spray on contact. | One health tick. A full block bends the shield and leaves the fighter planted. |
| Guard | Cyan carbon copies fan out with three dry clacks. A narrow highlight runs along the new edge. | Shield until consumed or expired. One gold next-hit pip until used or the turn ends. |
| Expose | A crooked magenta cancellation stamp snaps shut on the target. Cross out the affected hit value, then settle on the smaller number. | Weakness until the target attacks, even across rounds. Two next-hit pips on the caster for this turn. |
| Double | Two torn receipts on different arcs, 120–150 ms apart. Give the first a heavier punch if it carries a bonus. | Two contacts share the shield. Only the first spends weakness and next-hit bonuses. Rush and accumulated power affect both. |
| Cash In | Pull the actual shield sheets inward, fold them into a coin and launch it. One gold ring expands at contact. | Remove the shield and update the forecast at release. Skip the conversion if shield is zero. |
| Rush | Amber coffee steam starts at the cup. Add a short stepped trail to every boosted projectile. | Steam and trails expire at turn end. |
| Grit | A green wax seal clicks into a notch. Light the next notch at the start of each later round. | A growing power count. No immediate damage flash. |

For Schmit, use the red marking pen for Expose and the overpriced memoir for Strike. Give the police a blue citation and a perforated tear, the politician a ribbon of red tape, the shift manager a time-clock punch and the landlord a jangling key ring. Preserve the same contact timing and shield response so players can transfer what they learn.

## Where the shaders and animation will earn their cost

1. **Contact first.** The current [feedback animation](crates/ht_battle_view/src/feedback.rs) slides static fighters by up to 72 and 34 pixels across a gap of roughly 600 pixels. Their motion starts together. Draw anticipation, release, hit and recovery poses with feet planted. Start with the student tightening their grip and Schmit drawing back his pointing hand. Recoil starts only when the prop arrives. Use a short local freeze of 40–60 ms for a strong hit.
2. **Preserve the pixel art.** The [current shader](crates/ht_battle_view/src/hit_flash.wesl) mixes one colour over the whole sprite. Sample neighbouring alpha to pick out a one-texel silhouette edge and brighten the struck side for two or three frames. Use a separate mask for the paper shield. Keep the faces legible. No continuous bloom, full-screen flashes or distortion.
3. **Ground the actors.** Darken the distant masonry slightly behind the heads. Keep the sky and warm lamp reflections. Anchor a tight contact shadow to each foot. Use a small masked, stepped glint on wet stones only. Give the cup a steam cycle and the professor a blink or impatient finger tap. These can be sparse hand-drawn frames.
4. **Shorten routine playback.** [The queue](crates/ht_gui/src/battle_feedback.rs) allocates 1.2 seconds per ordinary card, so four enemy cards can take 4.8 seconds. Try 80–120 ms anticipation, 130–180 ms travel and 100–160 ms recovery. Aim for 350–500 ms per simple action. Let particles finish independently. Reserve longer holds for a broken shield, a decisive combo or the final blow. Reduced motion should retain the two numbers, icons and forecast changes while suppressing travel, shake and flashes.

## First implementation pass

Start with Guard → Expose → Double → professor reply in the practice binary. The biggest dependency is the information passed to the renderer.

- [Combat resolution](crates/ht_battle/src/lib.rs) totals Double before reporting damage. Record ordered hits with absorbed and lost HP as the rules resolve them. Preserve the existing totals. Splitting a total of 5 evenly would misrepresent the combo.
- [Campaign feedback](crates/ht_core/src/game/encounter.rs) records damage and gains. Expose and fully blocked attacks can produce an empty change list. Carry the card ID, kind, source, target, shield spent, weakness and next-hit changes through to the view. Have [Routes](crates/ht_gui/src/routes/battle.rs) consume the same action information.
- Advance displayed HP and badges on the relevant contact. Keep the old enemy plan on screen until its last card resolves. Drive [card exit](crates/ht_cards_view/src/animation.rs) toward the casting hand and let the prop take over there. Leave the simulation authoritative.
- Check a full block, a shield breaking between hits, a lethal first hit, and a Rush-boosted Double. Test at small window sizes with keyboard focus and reduced motion. A player should be able to explain why the second receipt was weaker without opening the log.
