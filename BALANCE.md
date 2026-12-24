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
