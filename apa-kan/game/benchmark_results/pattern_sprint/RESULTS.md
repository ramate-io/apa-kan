# Pick Developed with Reduced Extremum (II-C)

**Reintegrate II-C for human testing. Keep Classic with Reduced Extremum (I-C) as the faster fallback.** Both turn the contest into making and defending patterns. Developed gives players a reason to preserve useful sites when a plan fails. In [permuted 50300](TRACES.md), the same three Fan sites help win by Wheel after two forced defenses. Across 200 games, four families cleared the reporting cutoff and none supplied half the sole-family wins. Classic finishes faster, but Crescent alone supplied two thirds.

**The main risk is pace.** Developed took longer in 138 of 200 matched seed/palette pairs, including 81 of 120 fresh pairs. It had 30 games with a quiet run of at least 12 turns against Classic’s 11. A human session may be too long. Test whether players spot the five-site plans, enjoy looking for the one saving reply and can sustain attention through the late game. If they struggle, use I-C. Neither preset is validated by human preference data.

[All tables by palette](TABLES.md) · [Trace examples and counts](TRACES.md) · [Screen decision before confirmation](https://github.com/ramate-io/apa-kan/blob/edeaeb6baafb270a3c1ad73140d4f41bf548cb41/apa-kan/game/benchmark_results/pattern_sprint/SCREEN.md) · [Build, compatibility and LOC](ENGINE.md) · [Reproduction](README.md)

## Fresh evidence first

| Sample | P1 W-D-L | P1 decisive, Wilson 95% | Hold | Lockout | Turns median / p90 | Peak | Broken / answered | Largest sole family | Represented |
|---|---|---|---:|---:|---:|---:|---:|---:|---:|
| II-C fresh, 120 | 61-4-55 | 52.6% (43.6–61.4) | 102 | 14 | 72 / 132 | 14 | 154/256 | 34/95 | 5 |
| I-C fresh, 120 | 64-4-52 | 55.2% (46.1–63.9) | 106 | 10 | 53.5 / 122 | 13 | 174/280 | 68/99 | 4 |
| II-C total, 200 | 102-4-94 | 52.0% (45.1–58.9) | 176 | 19 | 69 / 124 | 14 | 271/447 | 65/164 | 4 |
| I-C total, 200 | 105-5-90 | 53.8% (46.8–60.7) | 180 | 15 | 53 / 105 | 13 | 305/485 | 112/168 | 3 |

- Confirmation weakened II-C’s case for pace and lockout. It retained 85% Hold finishes and 11.7% lockouts. Its leading family fell to 35.8% from 44.9% in screening. Classic’s share rose to 68.7%. The difference in the mix of wins persisted despite small changes in balance. Both games ended by Hold in 161 matched pairs, only Classic in 19 and only Developed in 15. Five pairs had neither.
- Both total samples met the seat, lockout, Hold and occupancy preferences. None of the 720 games ended within 12 turns. Broken Holds ran just above the preferred ceiling at 60.6% for II-C and 62.9% for I-C. Developed missed the 30–55 pace target. Classic missed the family breadth and concentration preferences. Double Triangle had eight sole wins, just below the nine needed in II-C. There were twelve multi-family wins per finalist.
- The screening seat swings attenuated. On fresh standard/permuted palettes P1 won 30/57 and 31/59 decisive II-C games, and 32/58 on each I-C palette. Cumulatively II-C still spans 55.7% to 48.5% P1, 7 to 12 lockouts per 100 and 45.7% to 33.7% top-family concentration. I-C spans 56.1% to 51.5% P1. The two palettes do not exchange seats. Shared seeds and finalist selection limit inference. Wilson intervals are descriptive. The data do not establish a seat advantage.
- Search broke every answerable claim for which a legal break existed (716/716). Thus break rates largely measure how often a defense existed under this policy. Human players could miss remote breaks. The 55,405 budget hits in 56,183 actions (zero at depth zero) limit conclusions about stronger play. No extra weights or search tuning were used.

## What the matrix isolates

In **A**, Classic led Developed 22–19 in pattern endings per 80 and finished nine turns sooner at the median. Both had more than 60% lockouts. In **B**, Classic led 34–29 and their medians were 67 and 68. Developed spread its wins better at the cost of eight more lockouts. In **C** both finished 74 by Hold with five lockouts. Developed’s main benefit was variety, at a 13.5-turn median cost in screening.

Moving **A to B** retained identical support arithmetic while changing contact aggregation. Across the two books Hold wins rose from 41/160 to 63/160 and lockouts fell from 103 to 90. The sets of positions reached differed. Moving **B to C** reduced normal and failed-braid pressure, taking Hold wins to 148/160 and lockouts down to 10. More friendly contacts now support MOVE. Both books gained about two legal MOVEs per free turn and a larger peak board. Capture and mobility changed together. A game can have legal MOVEs on almost every turn and still end by lockout, especially when the last pieces lose support and legal home placements disappear.

## Run and reproduce

All times are UTC on 24 December 2026. [Smoke](smoke.tar.gz) was separate. [Screen](screen.tar.gz) ran 18:13:11–19:12:29 with 480/480 completed and validated. The [selection](SCREEN.md) was recorded at 19:13:04 and pushed before [confirmation](confirm.tar.gz) ran 19:13:10–19:43:21 with 240/240 completed and validated. There were no timeouts, missing seeds or dropped games. The frozen engine was `727830aae1a1920ce8cadb3e282ef771594b6aa8` for all 1,829,970,964 scored search nodes. The [archives](SHA256SUMS) were extracted and compared with the original files. Summaries from extraction were identical, and the extracted smoke games passed a second replay. [Machine-readable comparison](comparison.json.gz) includes occupancy and outside-home development on every turn.

Run the [protocol](README.md) with `finalists=I-C,II-C`. Use 50300–50339 for screening and 60300–60359 for confirmation. Each pairing is exactplay minimax against itself with mixed same-deck generation, search pick, SUM zags, no depth probe and `nodes:33000,iters:650`. Replaying verifies actions against regenerated drafts and outcomes. It does not rerun the move search.

## Local play and remaining integration

From the repository root on a machine with Bevy desktop prerequisites, run one of these commands. The first uses two humans sharing a device. The second assigns the black pieces to minimax. Use `--book classic` for the fallback.

```sh
cargo run --locked -p apa-kan --bin apa-kan -- --book developed --capture reduced-extremum --bot1 human --bot2 human --seed 80300
cargo run --locked -p apa-kan --bin apa-kan -- --book developed --capture reduced-extremum --bot1 human --bot2 minimax --seed 80300
```

Before enabling production play, test full sessions with humans and measure actual minutes and missed defenses. Add current illustrated family and pending-mask guidance to small screens, verify hot-seat privacy and accessibility, migrate stored rules and replays, synchronize hosted clients and servers, and regression-test web, mobile and puzzles. Keep the live Control default until a separate rollout decision.
