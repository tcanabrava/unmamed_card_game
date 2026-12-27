# Difficulty presets

| Difficulty | Destinations | Starting money | Grades | Social | Support every 5 rounds |
| --- | ---: | ---: | ---: | ---: | ---: |
| Easy | 50 | €1,500 | 15 | 7 | €350 |
| Normal | 100 | €800 | 12 | 5 | €150 |
| Hard | 150 | €600 | 11 | 4 | €100 |

`assets/data/difficulties.json` overrides starting resources and support payments.
Normal's empty entry inherits the baseline in `config.json`. Payment timing still
comes from `config.json` (`rent_interval`); presets do not change rents, movement
costs, encounter targets, police behaviour, season timing or the deadline.

The chooser displays resolved values before a new run starts. The HUD shows the
current support payment and interval. Each run receives its selected starting
resources once; support uses the existing upkeep schedule, before rent.

Custom data sets may omit `difficulties.json`; all difficulties then retain the
custom base resource rules. If supplied, the file must define easy, normal and
hard. Individual fields are optional and inherit base values. Unknown fields,
negative money/support, starting grades at/below expulsion or above 20, and social
outside 1–10 are rejected before a run is replaced.

## Bot comparison

These measurements use the maps and rules at commit `e1f8d88`; subsequent GIS
corrections can change results. Using the unchanged Smart bot and identical game seeds 0–999, destination count
alone produced graduation rates of 2.1% (Easy), 7.0% (Normal), and 7.6% (Hard).
Fewer destinations removed useful services, so count alone did not produce the
intended difficulty order. With the resource presets, the same seeds produced
11.5%, 7.0%, and 4.6%; Normal's results are unchanged.

A larger check with seeds 0–4999 produced:

| Difficulty | Graduated | Broke | Stuck |
| --- | ---: | ---: | ---: |
| Easy | 558 / 5,000 (11.2%) | 338 (6.8%) | 0 |
| Normal | 348 / 5,000 (7.0%) | 666 (13.3%) | 0 |
| Hard | 209 / 5,000 (4.2%) | 1,112 (22.2%) | 0 |

These figures check relative direction, not human win-rate targets. The bot does
not model the GUI's fog of war, and human playtesting is still needed. Easy remains
a challenging game in this simulation; the presets have not been tuned to a claimed
human success rate. Expulsion and burnout remain common outcomes.

Reproduce each preset:

```sh
RUSTC_WRAPPER= cargo run --release --offline -p ht_core --example sim -- 5000 smart easy
RUSTC_WRAPPER= cargo run --release --offline -p ht_core --example sim -- 5000 smart normal
RUSTC_WRAPPER= cargo run --release --offline -p ht_core --example sim -- 5000 smart hard
```

Use `random` for the random bot, or append `trace` for individual event logs.
Tests check actual starting resources, support timing, unchanged Normal defaults,
custom-data fallback, partial overrides and invalid preset rejection. Bot-rate
percentages are recorded observations rather than brittle automated assertions.

## Campaign recovery

The [course simulator](CAMPAIGN.md#test-full-campaigns) played seeds 0–499
for each of the 16 country and course pairs on Normal. Each pass covers
8,000 runs with the rotating campus timetable. The second pass includes
immediate recovery at 3 Social and a single **Call home** per run. The smart
bot uses its call at the first opportunity unless it can leave the chapter.

| Student group | Rules | Burnout | Deadline | Reached exam | Graduated |
| --- | --- | ---: | ---: | ---: | ---: |
| Avelune and Brumere | Before | 27.9% | 26.2% | 17.7% | 9.1% |
| Avelune and Brumere | With recovery | 10.7% | 34.8% | 22.3% | 11.4% |
| Cindrel and Dovaryn | Before | 51.7% | 29.4% | 12.2% | 7.6% |
| Cindrel and Dovaryn | With recovery | 32.5% | 42.8% | 17.2% | 10.8% |

Both groups reached the exam more often. The deadline became the most
common ending in both groups. A player can save the call for a later chapter
or try a Help card before rolling. The simulation does not estimate how
often players would choose either strategy.

```sh
cargo run --release -p ht_core --example sim -- --courses 500 normal
```

## Stores and debt

Rules and prices are in `assets/data/stores.json` (delete the file and there are
no stores and no debt). Bookshops sell three cards, priced by rarity, and restock
every three rounds. Recycling points remove a card for good: €70, then €30 more each
time, never below 10 cards. Two deals a round; trading leaves the turn's action
free. Bills nobody could pay used to vanish. They are now debt, collected in
instalments of up to €100 on rent days, still on top of the eviction. The
instalment only takes what is left after the rent, so debt alone never costs the
student their home.

Seeds 0–1999, Smart bot:

| Difficulty | Stores | Graduated | Deadline | Broke | Exam Proctor won | Final deck | Removed |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Easy | no | 48.6% | 19.1% | 0.2% | 42% | 26.3 | – |
| Easy | yes | 52.5% | 21.9% | 0.2% | 53% | 25.4 | 3.4 |
| Normal | no | 28.9% | 35.7% | 0.8% | 44% | 25.0 | – |
| Normal | yes | 33.0% | 39.0% | 0.8% | 54% | 24.0 | 2.2 |
| Hard | no | 22.6% | 37.6% | 1.4% | 46% | 24.2 | – |
| Hard | yes | 28.9% | 41.9% | 2.2% | 56% | 23.5 | 2.2 |

```sh
cargo run --release -p ht_core --example sim -- 2000 smart normal
cargo run --release -p ht_core --example sim -- 2000 smart normal --no-stores
```

In 600-game trials where a deal took the turn, every layout lowered graduation:
the deadline costs more than a better deck earns.

These rates cannot be compared with the older tables above. The bot also drafts
better now: it values cards by measured wins, which alone moved Normal from about
21% to 27% (seeds 0–999, without stores).

### What a card is worth

`battle_balance 300 --cards --season winter` adds three copies of one card to the
starting deck. That deck wins 74.1%. Only 7 of the 72 cards improve it: the
strong Guards (power 3–4) and one Expose with Recruit. Web-search cards are the
worst (30–50%). So most cards gained during a run make the deck weaker, which is
what the recycling points are for.

### Rarity

Weak cards are part of the game: they make strong ones worth finding and give the
recycling points something to do. `rarities.json` sets how often a slot in a
chapter reward or a bookshop holds each kind, and its price. Cards that fight
alike must share a rarity. No card changed its power.

| Rarity | Cards | Slot odds | Price |
| --- | ---: | ---: | ---: |
| Photocopy (common) | 38 | 60% | €60 |
| Stamped (uncommon) | 24 | 30% | €100 |
| Notarised (rare) | 10 | 10% | €170 |

The "Stores and debt" table above was measured before this, with every card at
€90. With rarity (seeds 0–1999, Smart bot, stores / no stores), the graduation
rates are 55.0% / 50.5% on easy, 31.7% / 25.8% on normal and 27.0% / 24.5% on hard.

## Street fights

On arrival, the patrol and fixed encounters take priority. For a random
encounter, `street.json` sets the chance of picking someone from the local
crowd. In summer it's 70% on the first arrival and 100% after a quiet stop.
In later chapters the first three stops are quiet, then it's 60%, then 100%.

At room listings, a campaigner canvasses tenants. Choosing a viewing starts
the landlord battle that can give you a room. Outside restaurants, a man asks
for change for coffee. Both he and the campaigner can approach you on streets
and at transport hubs. The waiter still catches you if you eat and run.

In `street.json`, `locals` adds opponents at named stops to the usual venue
and seasonal lists. Once someone is picked, `appearance` sets the chance
they approach. It's 45% for the Campaigner, 50% for the Fake Charity Collector,
55% for the Beggar and Petition Scammer, and 65% for the Pickpocket and
Gare Drug Dealer. Everyone else approaches every time they're picked.
A miss counts as a quiet stop and nobody takes their place.

| Opponent | Where to find them | Cost of losing |
| --- | --- | --- |
| Gare Drug Dealer | Gare Centrale and Rue de Strasbourg. He also starts on Rue de Strasbourg in summer. | 1 Social |
| Pickpocket | Transport hubs, streets, Grand-Rue, Cloche d’Or shopping centre, Place d’Armes and Glacis | €25 |
| Fake Charity Collector | Grand-Rue, Cloche d’Or shopping centre, Auchan Kirchberg and Place d’Armes | €10 |
| Petition Scammer | Universities, Place d’Armes, Place de Paris and Glacis | €20 |

Winning or losing a street fight leaves the turn's action free. Running away
costs the turn. Beating one opponent brings 1 Social and no card.

Each of the six opponents above gained 1 power on each of their four cards.
The table compares `df17862` with that change, the new appearance rates and
the three new pairs. The Smart bot kept its last attack card when recycling
in both versions. Seeds 0–1023 cover all 16 course and nationality combinations
equally on each difficulty. Appearances count each of the six individually,
including helpers. Street win rates count each fight once, across all opponents.

| Difficulty | Appearances per run | Street fights per run | Street win rate | Graduated |
| --- | ---: | ---: | ---: | ---: |
| Easy | 4.91 → 3.06 | 9.03 → 7.59 | 76.7% → 61.3% | 33.6% → 31.8% |
| Normal | 4.31 → 2.54 | 10.07 → 8.82 | 71.3% → 58.5% | 16.6% → 15.2% |
| Hard | 5.90 → 3.63 | 12.27 → 10.46 | 72.9% → 61.0% | 5.8% → 3.8% |

An earlier test before bosses used seeds 0–1999 and 0%, 65%, 100% in
the later chapters. Battle counts cover runs that reached the defence.

| Difficulty | Battles before | Battles now | By chapter | Graduated before | Graduated now |
| --- | ---: | ---: | --- | ---: | ---: |
| Easy | 18.2 | 30.6 | 4.2 / 8.6 / 7.5 / 10.2 | 55.0% | 53.2% |
| Normal | 17.1 | 29.8 | 4.1 / 8.3 / 8.2 / 9.2 | 31.7% | 38.2% |
| Hard | 17.1 | 30.3 | 4.1 / 8.9 / 8.6 / 8.7 | 27.0% | 32.6% |

"Battles before" comes from seeds 0–999. With the enemies' usual prizes instead
of 1 Social, Normal rose to 41.5%; with no prize at all it fell to about 27%,
through burnout (seeds 0–999, slightly lower odds of a fight).

## Bosses

Nobody used to drop out in the first two chapters, and only the deadline and the
defence stopped the others. `bosses.json` puts someone at the exit of each chapter
(delete the file and the exits are open). At half health a boss changes its rule
and, from the next round, its cards. The rule is on screen from the first round.

| Chapter | Boss | Health | Second phase |
| --- | --- | ---: | --- |
| Arrival | The Landlord | 20 | Your Guards give half shield |
| The Semester | Prof. Schmit | 16 | Repeating a kind of card in a turn does nothing |
| Winter Exams | Exam Proctor | 20 | Two actions a round |
| The Thesis | Thesis Supervisor | 20 | Viva, recovers 4 |

Losing or running costs the turn and the boss recovers. Winning brings a notarised
card and the chapter reward. The table shows normal. Easy has the same health and no
second phase (the Supervisor keeps the usual Viva). Hard adds 8. Street fights are
rarer after the first chapter to make room.

Bosses were first measured without injuries, when they had 2 more health on easy, 8 on
normal and 4 on hard (seeds 0–1499, Smart bot):

| Difficulty | Graduated | Battles in a full run | Boss fights won, by chapter |
| --- | ---: | ---: | --- |
| Easy | 56.0% | 31.8 | 93% / 64% / 76% / 45% |
| Normal | 31.4% | 33.8 | 78% / 46% / 43% / 25% |
| Hard | 22.4% | 35.2 | 70% / 36% / 35% / 18% |

On hard, bosses alone could reach about 13%, but at 4 to 8 attempts per boss from the
second chapter on. Injuries close the gap instead.

## Injuries

Every defeat takes the turn or the student's health. Losing to a boss, in a class or
on a viewing already costs the turn. Losing a street fight, or being caught during
the System's turn, leaves the turn and starts the next battles with less than 12
health (`injuries.json`; delete it and nothing hurts).

| Difficulty | Per defeat | At most |
| --- | ---: | ---: |
| Easy | 1 | 2 |
| Normal | 1 | 3 |
| Hard | 2 | 4 |

A night at home heals 2 and takes the turn. A hospital heals everything for €60 (€90
in summer, like all prices) and leaves the turn free, so a bed costs time and a doctor costs money. The hospitals are
at Place de Paris, Auchan Kirchberg and Confucius, the stops nearest to the real ones.

The targets are 30% on normal, 10% on hard, and about 30 battles. Seeds 0–1499,
Smart bot (graduation without injuries: seeds 0–599):

| Difficulty | Graduated | Without injuries | Battles | Boss fights won, by chapter |
| --- | ---: | ---: | ---: | --- |
| Easy | 49.9% | 62.0% | 32.0 | 95% / 74% / 76% / 45% |
| Normal | 28.1% | 41.5% | 31.7 | 92% / 74% / 52% / 38% |
| Hard | 11.9% | 32.3% | 34.5 | 76% / 42% / 29% / 16% |

What did not work (seeds 0–499): 3 health for every defeat left normal at about 2%.
One point for every defeat reached the target on hard, but a bot that never went to a
hospital did as well as one that did, because the next lost class undid the treatment.

## Pairs

A pair replaces a solo street fight. Winning pays 2 Social. Losing counts
as one defeat and both opponents take their share.

The following pairs can appear from autumn (chapter 2) onward. Only the
first opponent can bring the second, so the dealer stays in the Gare area.
Once the first opponent approaches, the chance of a partner is 15% on Easy,
35% on Normal and 60% on Hard (`backup_from` and `backup_chance` in `pairs.json`).

| Pair | The helper's trick, while both stand |
| --- | --- |
| Petition Scammer + Campaigner | The student starts every round with 1 Weak |
| Fake Charity Collector + Beggar | The Collector starts every round with 3 shield |
| Gare Drug Dealer + Pickpocket | If the student's last card was an attack, the dealer's next hit is +2 |

Either opponent can start a fight for the original pairs below. They use
the chapter odds in `chance`.

| Pair | The helper's trick, while both stand |
| --- | --- |
| Landlord + Councillor | The Landlord starts every round with 3 shield |
| Police + Drunk | The student starts every round with 1 Weak |
| Prof. Schmit + Colleague | If the last card was an attack, the professor's next hit is +2 |

Aiming is free and can change before every card. Each has about half their health (55% on
hard) and announces one or two cards. Beating one cancels their announced cards; the
survivor gains 1 power and goes back to a full d4 of replies.

The original playtest covered only these last three pairs.

| Difficulty | Chance: first chapter | Later | Pairs per game | Won |
| --- | ---: | ---: | ---: | ---: |
| Easy | 0% | 0% | 0 | |
| Normal | 0% | 35% | 1.4 | 41% |
| Hard | 30% | 60% | 3.4 | 55% |

The Smart bot picked a target for every card on seeds 0–1499.

| Difficulty | Graduated | Without pairs | Battles |
| --- | ---: | ---: | ---: |
| Easy | 49.9% | 49.9% | 32.0 |
| Normal | 27.9% | 28.1% | 31.3 |
| Hard | 12.0% | 11.9% | 34.4 |

## Clothes

Some people judge the student by their clothes (`garments.json`; delete it and nobody
cares). Whoever is impressed gives the student 5 shield at the start of the fight (3 on
hard); whoever is put off starts with 5 shield themselves. Skin and hair never matter.

| Garment | Price | Helps against | Hurts against |
| --- | ---: | --- | --- |
| Hoodie | €20 | | |
| Suit | €60 | Landlord, Housing Office, Councillor, Thesis Supervisor | Drunk, Shift Manager, Colleague |
| Coat | €50 | Drunk, Police, Shift Manager, Christmas Vendor | Prof. Schmit, Waiter |
| Sweater | €50 | Prof. Schmit, Colleague | Landlord, Waiter, Police |

The first set is free. Another one is sold at `grand_rue`, `cloche_mall` and `kirchberg`, at
that place's price level (a €60 suit is €90 on Grand Rue), and
replaces the old one. Seeds 0–699, Smart bot, by the clothes it started in (one point is
within the noise, about 2 points on normal):

| Difficulty | No rules | Hoodie | Suit | Coat | Sweater |
| --- | ---: | ---: | ---: | ---: | ---: |
| Easy | 51.6% | 54.7% | 51.1% | 51.6% | 55.1% |
| Normal | 28.7% | 29.9% | 28.7% | 30.9% | 33.0% |
| Hard | 10.7% | 10.9% | 15.0% | 12.4% | 14.9% |

Nobody dresses for the Exam Proctor: when the sweater helped there, too, it graduated 52%
of the games on normal. The bot buys only where it already is, because a detour costs a
round and that is worth more than the shield. `--no-clothes` and `--wear=ID` repeat this:

```sh
cargo run --release -p ht_core --example sim -- 700 smart normal --wear=suit
```
