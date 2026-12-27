# Luxembourg battles

Play up to three cards each round. Before the first card of a fight, **Risk D4** replaces the opening three actions with the face rolled. A four gives one extra action, a three breaks even, and a one or two costs actions. Playing or passing closes the offer. Unused actions expire.

Hover **Risk D4** or hold **F1** for the odds. You have a 50% chance of fewer actions, 25% of keeping three and 25% of getting four. Press **Space** to roll. **Enter** or **Space** reveals the result early, then returns you to your hand on the next press.

The opponent shows its plan first. **Incoming** is the actual HP you would lose if you ended the turn now. It includes your shield, their bonuses, weakness and the order of their cards. Attack numbers on your cards include your current bonuses, before enemy shield. Both sides use the same seven moves.

Hover a card to preview playing it and then ending your turn. The student’s striped bar shows the cost of the reply. Gold stripes on the opponent’s bar show damage after shield. Previewing a winning card removes the reply. In campaign and practice, selecting a card locks the preview until you play, cancel or select another card.

Hold **Shift** and click cards or press **1–9** to rehearse a turn. Violet
numbers mark the order. The forecast assumes you pass after the last step.
Each attack shows its strength at that point in the sequence. Remaining
cards update as you build the combo. **KO** ends the fight, a blue heart
shows how much HP a rescue would leave, and a red **♥ 0** warns that the
next play would expose you to a lethal reply. Unused cards dim when the
sequence ends.
You can use as many actions as you have left, including a fourth from the D4.
**Backspace** undoes a step and **Escape** clears the sequence. Release
**Shift** to return to your hand. Rehearsal never spends or queues cards.

| Move | Effect |
| --- | --- |
| Strike | Deal the displayed damage. |
| Guard | Block damage through the opposing turn. Add 1 to your next hit this turn. |
| Expose | Weaken their next hit by the printed amount. Add 2 to your next hit this turn. |
| Cash In | Spend all your shield for that much extra damage. The preview already includes it. |
| Double | Hit twice. Rush and accumulated Grit apply to both hits. Weakness and the chain bonus apply only to the first. |
| Rush | Add power to every hit this turn. |
| Grit | Increase attack power at the start of every subsequent round. |

Guard and Expose bonuses stack until the first hit or the end of the turn. Weakness stacks until the weakened fighter attacks, even across rounds. Shield absorbs damage before composure drops. A blocked strike still spends its one-hit modifiers.

## Bachelor Courses

Pick a course below the country flags in New Game or Routes. All courses
are open to newcomers and determine your starting deck. Your funding, support cards and deck size stay the same.
Some modifier cards change, so check their travel bonuses before using them.

| Course | Start with | Play for |
| --- | --- | --- |
| Liberal Arts | The original starting cards | Flexible turns with a mix of files, allies and double hits. |
| Law | *Colour-coded*, *Put It in Writing*, *Ask My Flatmate* | Stockpile files, then spend them on an Appeal. Keeping files also reduces rent against the landlord. |
| Computer Science | *Liquid Dinner*, *Separate Bills*, *Château du Tap* | Use Espresso before Double. Recover clears the debt while keeping the boost. *Footnote 12* steals shield before striking. |
| Social Work | Two copies of *Mum Sold the Car*, *Tenants’ Meeting*, *You Live Here Too?* | Recruit early. Allies shield you every round and boost every Rally. Play *Which Bit?* first to weaken the reply and build Chain. |

The first three chapter drafts each include a featured card for your course.
You can still pick any card. Saves remember your course, and saves from before
course selection keep their existing cards and use Liberal Arts.

## University timetable

The first action at every university follows a three-round timetable. Round 4
starts the cycle again. The timetable follows the campaign round, so visiting
another campus on the same turn gives you the same assignment.

| Rounds | Action | Opponent | Victory |
| --- | --- | --- | --- |
| 1, 4, 7… | Attend class | Prof. Schmit | 8 ECTS and 2 grades |
| 2, 5, 8… | Defend the group project | Sabotaging colleague | 6 ECTS and 1 social |
| 3, 6, 9… | Sit the midterm | Exam proctor | 10 ECTS and 2 grades |

The library and residence application keep their usual slots. Studying in
the library earns 3 ECTS and 1 grade at the cost of 1 social. An opponent
waiting at a campus entrance can still challenge you on arrival.

## Battle seasons

Each chapter you clear advances combat by one tier. City weather follows the
calendar independently. Resting or spending more turns on a map cannot change
which opponent rules you face. The separate Routes mode keeps its own clock.

| Chapter | Battle season | What to watch for |
| --- | --- | --- |
| Arrival | Summer | Learn each opponent’s signature pair and passive. Expect one to four reply cards. |
| The Semester | Winter | **Heating Not Included** adds 1 Weak on rounds 3, 6, 9 and so on. Play Recover before attacking. Opponents open with 1 shield and play at least two cards. |
| Winter Exams | Spring | **Deadline** adds 2 damage to the first reply hit for each unused action. Most enemies play at least three cards. Rehearse your last card before passing. |
| The Thesis | Autumn | **Generational Wealth** turns leftover enemy shield into 1 permanent Power each turn. Break their opening 2 shield or steal it. Deadlines still apply. |

From Winter onward, each opponent gets an extra copy of their signature attack.
Spring and Autumn opponents use their tactics from the first round and prioritize
attacks at 6 or less student HP. They commit before you play. The supervisor
keeps 30 resolve and can still roll a two in the last two chapters. In Autumn
they gain 1 Grit on entering Viva at half health.

Clearing Arrival also earns an opening bonus for every subsequent fight.
Liberal Arts gets 1 shield, Law gets 1 file, Computer Science gets 2 Rush and
Social Work gets 1 Chain. Your three actions and optional opening D4 stay the same.
A fight saved before battle seasons were introduced finishes with its original
rules. The next one uses the current chapter.

Use `--course liberal-arts|law|computer-science|social-work` to preselect a course in campaign,
Routes or battle practice. [Compare the four decks against the same opening](crates/ht_battle_view/README.md#compare-bachelor-courses).

## Student combinations

Read the second tag on the card. Hover or select it to see the rule and the resources you will spend. Files and allies last until the fight ends. Weak reduces the first hit of your next attack.

| Strategy | Setup | Payoff |
| --- | --- | --- |
| Bureaucracy | **File** stores one document, up to three. | **Appeal** spends the whole stack for +2 per file on the first hit. |
| Caffeine | **Espresso** adds Rush and 1 debt. | Each attack banks +1 for the next attack this turn. Double counts as one attack. |
| Borrowed money | **Credit** adds 2 shield, already included in the fan, and 1 debt. | Cash In can spend that shield immediately. Each debt turns into 1 Weak next round. **Recover** clears both debt and current Weak. |
| Academic fraud | **Plagiarise** takes up to 2 enemy shield before the move. | Keep the stolen shield for defense or spend it on Cash In. Steal the last point from the councillor to avert a U-turn. |
| Collective action | **Recruit** gains one ally, up to two. | **Rally** adds 1 per ally to the first hit. Each ally also gives 1 shield at the start of each subsequent round. |

## Enemy combos

An arrow in the plan links a signature pair. Hold **F1** or hover over the
plan for its name and a way to counter it. The opponent commits to the order
before you play. Changing your shield or weakening the opponent changes the
forecast while the cards stay put.

For example, Schmit’s **Paywall to Graduation** pairs *Grade the Broken
Projector* with *Prescribe My €45 Memoir*. Expose adds 2 to the book’s 4.
Block all six and you’ll see **Combo denied!** Later attacks in the plan still
resolve. The incoming total already includes the combo.

The supervisor switches from **Death by Revision** to **Publish and Perish**
when Viva starts. The new pair can appear from the next deal.

From round two, opponents adapt their plans to the public board. The
councillor can spend a one-action turn in committee to build shield for a
U-turn. On impound rounds, police can play Guard *after* their signature
fine to carry shield into the next round.

**Double counts as one attack card.** Two Doubles can meet a late
attendance quota against Schmit. Against police, the same sequence incurs
a repeat-offence fine. These bonuses affect only the first hit of a reply,
even when the first enemy attack hits twice. The forecast includes them.

## Enemy perks

The line under the opponent’s health describes their perk. Incoming already accounts for it.

| Opponent | Perk | How it works |
| --- | --- | --- |
| Professor | Tenure | Grit grants 1 shield. To avoid +2 on the first hit, play one attack card in rounds 2–3 and two per round from round 4. |
| Housing office | Red tape | Expose also grants 1 shield. |
| Landlord | Deposit | Guard banks 2 points. Rent adds 1 to the first hit from round 3 and 2 from round 5. Each file you keep cancels 1. |
| Shift manager | Overtime | Rush banks 1 point. After three or more cards, your next turn has two actions unless your last card was Recover. |
| Waiter | Surcharge | Each attack gets +1 on its first hit while you’re Weak. |
| Police | Impound | The leftmost card is held on even rounds. In any round, playing two or more attack cards adds 2 to the first hit. |
| Councillor | U-turn | Each point of shield left when you pass adds 1 to their first hit, up to 3. Even a partial break helps. |
| Campaigner | Sound bite | Ending your turn on an attack adds 2 to his first hit. Play a Guard last to deny it. |
| Beggar | Spare change | Leaving any actions unused adds 1 to his first hit. |
| Gare Drug Dealer | Repeat customer | His first hit gains 2 if you play the same kind of card twice in a turn. Two different Guards still count. |
| Pickpocket | Light fingers | Each Expose takes 1 shield from you if available. He can spend it on Cash In. |
| Fake Charity Collector | Matched giving | Each Guard adds up to 2 extra shield to match yours. You keep yours. |
| Petition Scammer | Fine print | Her first hit adds your unused Chain, up to 2. Attack before passing to spend it. |
| Colleague | Credit theft | Your remaining Rush gets added to their first hit. |
| Drunk | Hangover | Blocking even part of an attack gives the drunk 2 Weak. |
| Exam proctor | Silence | Each enemy Guard gives you 1 Weak. |
| Christmas vendor | Tourist price | The first hit gains 1 if you have no shield. |
| Thesis supervisor | Review → Viva | At half HP, Viva starts and grants 3 shield once. Cross the threshold with an Appeal spending at least two files to deny that shield. During Viva each enemy attack gains 1 damage unless weakened. |

## Try these hands

* **Keep the shield.** Play *I’m Skint* for 3 shield, *Gimme a Second* to weaken the next opposing hit by 2, then *The Belval Bus*. Its 3 becomes 8 with the chain and the file. You still have the shield.
* **Spend the shield.** Replace that last card with *Student Discount*. Its 2 becomes 10, but now only the weakness protects you.
* **Take the caffeine.** *Coffee No. 3* adds 2 to each hit of *Billable Hours*. That turns two hits of 1 into 6 total. Spend your last action on another attack to collect the extra +1 or on Recover to prevent the crash.
* **Read the opponent.** The professor can spring a quiz before taking attendance. The shift manager can invoke family loyalty to boost two wage deductions. The councillor can hide in committee to build shield and prime a strike. A landlord can cash in that shield instead.

The card catalogue has 72 player cards and 75 enemy cards across 18 opponent decks. The six new street opponents appear in the city campaign and in practice. Routes uses the councillor at housing council meetings and the shift manager at mini-jobs. The thesis supervisor is the Routes boss. The campaign's memory-based final exam remains separate.

Starting decks, travel utility, encounter rewards and chapter drafts still use the original card IDs. Updated content changes the save signature. Start a fresh run or regenerate development fixtures with `--prepare-playtests`.
