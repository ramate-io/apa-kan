# What limits capture in Developed C?

**Research only · #225 and #226 · keep this branch unmerged.** Keep the current 27-tile launch starter and C rules. The strongest post-launch question is whether the combination of many normal singles and fewer pressure sources confers a repeatable advantage in smaller collections. Test that before changing generation.

[All tables](results/tables.md) · [Seat-level results](results/seats.csv) · [Paired intervals](results/estimates.csv) · [Annotated games](TRACES.md) · [Recordings](archive/score) · [Methods](METHODS.md) · [Run and verify](REPRODUCE.md)

We played and replayed **1,200/1,200** games with 79,210 decisions. The 960 composition games include the 80 launch controls. Reusing those drafts with three additional treatments adds 240 games. All 40 independent starter pairs completed both seat orders. Twenty pilot games were excluded. Both bots used the same exactplay minimax policy with a 33,000-node / 650-iteration work limit, standard palette, clock off and a 200-action cap.

The relevant comparison for launch is **natural 27**. Its 80 games lasted 5,282 decisions. P1 won 31 and P2 won 49. Seventy-five ended in Hold and five in lockout. Six games had no enemy capture. Intervals below are paired 95% delete-one-seed-pair jackknife intervals, preserving both orders. Decision rates pool decisions. The two [pre-registered](PLAN.md) primary contrasts concern rule switches. Treat the remaining contrasts as exploratory, especially small or selected subsets. These are outcomes of this bot, sampler and budget.

## 1. Which ring shortages limit capture?

Both players redrafted after each designated type was converted to same-color normals. Each row compares against the same natural pairs and seats. An offer is a start with one or more legal enemy-removal actions. Each decision counts once. Values are changes per 100 decisions.

| Converted to normal | 27 offer change | 27 capture change | 54 offer change | 54 capture change |
| --- | ---: | ---: | ---: | ---: |
| Zags | −18.79 [−22.87, −14.71] | −3.62 [−4.46, −2.78] | −18.80 [−23.29, −14.30] | −4.08 [−5.18, −2.98] |
| Beads | −12.37 [−16.66, −8.08] | −2.70 [−3.54, −1.86] | −16.58 [−20.55, −12.61] | −3.37 [−4.14, −2.59] |
| Braids | −2.83 [−6.70, 1.03] | +0.66 [−0.12, 1.43] | −1.14 [−5.87, 3.59] | −0.42 [−1.33, 0.48] |

Zags and beads supply pressure. Removing either clearly reduced availability. There is no clear independent decrease from removing braids. Failed braids exert zero pressure. Fulfilled braids can protect a tile, and conversion changes mobility and SWAP eligibility. With no braids, the 27-tile draft averaged 4.38 normal singles versus 2.42 naturally, and SWAPs increased by 7.39 [4.24, 10.54] per 100 decisions. These interventions measure the whole effect of changing the collection and redrafting.

Ordinary low counts are a weaker test. Among 160 natural 27 seat-drafts, zero, one and at least two beads occurred 20, 52 and 88 times. The corresponding offer counts were 214/714, 642/1,697 and 910/2,871 decisions. There is no monotone gradient here. Only 2/8/150 seat-drafts fell in those braid bins and 2/6/152 in the zag bins. The low braid and zag bins are inconclusive. Every natural 27 eleven had at least two beads and zags combined. See [shortages](results/shortages.csv).

## 2. What do 27 extra tiles buy?

All 54 tiles reached each initial picker. All 47 remaining tiles reached extension. **All 960 larger seat-drafts picked at least one of the added tiles**, totaling 4,678 of 10,560 picks across profiles. The pools genuinely changed choices. The effect on the active eleven varied by ring type.

| Natural mean per side | Pool 27 → 54 | Eleven 27 → 54 | Paired change in eleven |
| --- | ---: | ---: | ---: |
| Beads | 3.05 → 5.91 | 1.80 → 2.10 | +0.30 [−0.003, 0.603] |
| Braids | 10.54 → 20.07 | 3.69 → 3.05 | −0.64 [−1.08, −0.19] |
| Zags | 8.47 → 17.75 | 3.73 → 3.36 | −0.36 [−0.83, 0.10] |
| Cost including emblems | — | 16.61 → 16.96 | +0.35 [0.19, 0.51] |

Natural 54 gave 32.32 capture offers per 100 decisions versus 33.43 at 27. The paired change was −1.12 [−7.47, 5.24], with captures +0.46 [−0.78, 1.70]. The picker used nearly all of its cost allowance. Changing both beads and braids to normals at 27 with natural picks held fixed gave 5.78 normal singles. Redrafting yielded 5.25 and replaced 2.54 of eleven tiles on average. All fixed-order diagnostic benches validated. [Supply](results/supply.csv) separates collection, secret seven, eleven, fixed picks and unique deployments.

## 3. Why do relatively few captures occur?

Of 5,282 decisions, 1,766 offered a capture and the bot selected 355 (20.1% of offers). Of the offers, **1,320 required a friendly casualty** (74.7% [70.5, 79.0]). The bot took 192/1,320 of these exchanges. It chose a clean capture at 142/446 starts offering one (31.8% [27.3, 36.4]). Of 355 actual capture actions, 213 were mutual. Another 55 actions lost friendly material only.

Pressure can come from either side. Of 389 enemy casualties, 219 had only actor-side pressure sources, 114 only opponent-side sources and 56 both. An all-normal initiating tile was involved in 127. The sources include zags on 235 casualties and beads on 183, with overlap. The braid protection diagnostic counted 29 tile saves, allowing the same tile to be exposed more than once. The shared FIFO saw 269 recoveries, 139 of tiles previously held by the other side. See [sources](results/pressure.csv) and [phases](results/phases.csv).

We count decisions, including each forced opening just once. There were no capture offers on the 480 forced starts. In free play the bot took 327/1,713 offers. During replies it took 28/53. Before the first geometric threat it took 70/484, after it 285/1,282. Availability, drafting, timing and exchange costs all matter. The logs cannot identify a player's reason for declining.

## 4–5. Which immediate option wins?

On natural 27, a clean capture and a beneficial flip coexisted at **32 decisions across 19 pairs**. The bot chose 19 clean flips (59.4% [41.7, 77.0]), four clean captures (12.5% [0.4, 24.6]), zero other tactical moves and nine neither. Without a gain option, it chose 138/414 clean captures. Only 32 of 446 clean-capture opportunities coincided with a beneficial flip. Immediate substitution can explain a small part of skipped captures.

| Starts with a common opponent ID | Starts | Captured a common ID | Flipped a common ID |
| --- | ---: | ---: | ---: |
| Natural 27, any capture and gain | 22 | 0 | 12 |
| Natural 54, any capture and gain | 30 | 1 | 23 |
| All 960 C games, any capture and gain | 448 | 33 | 237 |
| All 960 C games, both options clean | 122 | 15 | 65 |

With both alternatives clean on the **same** tile, launch controls had just three starts. One converted the common tile, one flipped a different tile, and one chose neither. This is too sparse for a stable launch-specific estimate. A common-ID offer and a common-ID hit answer different questions. [Choices](results/choices.csv) separates them, along with mixed actions. [Traces](TRACES.md) include both directions.

## 6–7. Do the mechanics substitute?

Each row below uses 80 games from the same 80 ordered drafts. The relevant denominator for opportunity and rate is all decisions. Selection divides by offered decisions.

| Enabled mechanics | Decisions | Capture offers → taken | Gain offers → taken | Mean actions | Mean occupied | Hold / lockout / cap |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| C, both | 5,282 | 1,766 → 355 | 273 → 157 | 66.03 | 10.53 | 75 / 5 / 0 |
| Removals only | 7,329 | 2,311 → 498 | — | 91.61 | 10.58 | 68 / 6 / 6 |
| Flips only | 3,765 | — | 606 → 351 | 47.06 | 11.56 | 80 / 0 / 0 |
| Neither | 5,845 | — | — | 73.06 | 14.14 | 76 / 1 / 3 |

**Disabling flips produced little change in capture frequency per decision.** The rate changed from 6.72 to 6.79 per 100, or +0.07 [−0.66, 0.80]. Availability changed by −1.90 [−5.89, 2.08] and conditional selection by +1.45 percentage points [−0.56, 3.46]. There were +1.79 [0.73, 2.85] captures per game alongside +25.59 [14.12, 37.05] decisions per game.

**Disabling removals increased gains from 2.97 to 9.32 per 100**, a change of +6.35 [4.94, 7.76]. Availability increased by 10.93 [8.97, 12.88]. Conditional selection shifted just +0.41 percentage points [−7.18, 8.00]. Peak occupancy reached 18 or more in 18/80 flips-only games and 4/80 C games. Four flips-only games reached 20, compared with zero controls. This is an observed concentration difference. It establishes no impossibility under C.

Taking both mechanics away increased mean occupancy more than adding the two separate changes would suggest. The interaction was +2.53 [1.63, 3.42] occupied sites. See [factorial results](results/tables.md#factorial). Disabling removals also lifts suicide restrictions, removes casualty routing and eliminates recovery. Trajectories diverge. The unchanged evaluator still rewards safe contacts in all cells. These are total effects on this policy, with no direct measurement of long-term intent.

## 8. How often does pressure spoil a surround?

On the same visited launch positions, **111/384 starts** with an intact enemy surround option lost every such option after removals (28.9% [20.9, 36.9]). For individual legal moves the count was 158/544 (29.0% [20.1, 38.0]). On chosen actions it was 19/176 (10.8% [6.7, 14.9]). These denominators answer different questions. A further 18,769 of 47,681 potential ADD placements were banned and never counted as legal alternatives.

Of 97 chosen hostile SWAPs surrounding the displaced partner before removals, 81 converted it. In ten the target died, in six a neighbor disappeared. This is a same-position resolution check, separate from the changed trajectories in question 7. See [prevention](results/prevention.csv).

## 9. How informative are early leads?

These are in-sample associations. Each entry gives wins / decisive non-tied leads, then tied scores in parentheses. No natural 27 games drew. Material means board plus bench. Preservation means fewer cumulative pressure casualties.

| Landmark | Observed | Flip leader | Material leader | Better preservation |
| --- | ---: | ---: | ---: | ---: |
| Before either side first became one site away | 78/80 | 8/10 (68) | 25/33 (45) | 16/24 (54) |
| Action 20 | 79/80 | 5/8 (71) | 24/33 (46) | 16/20 (59) |
| Action 40 | 72/80 | 23/29 (43) | 43/60 (12) | 32/47 (25) |
| Immediately before first Hold | 78/80 | 34/38 (40) | 53/66 (12) | 39/53 (25) |

At action 10 all 80 flip scores were tied. At 20 the preservation leader won 80% [61.4, 98.6], while a flip lead existed in only eight games. By the first Hold, flip leaders won 89.5% [79.7, 99.3], often late in the game. At action 40 seven of 29 flip leaders were later caught and six lost. [Lead tables](results/leads.csv) include draws, terminal snapshots, live-only denominators and two-tile thresholds. Later landmarks select longer games. Strong positions can produce both flips and wins.

## 10. What deserves another experiment?

**Replicate the one-sided 27-tile result.** The designated accounts won 37/80 natural games and 62/80 after replacing their beads and braids with normals (17 losses, one draw). That is +31.25 percentage points [16.91, 45.59]. Wins were 30/40 as P1 and 32/40 as P2. They won both orders for 26/40 pairs. Their mean normal singles rose from 2.40 to 5.05. Their captures fell 1.92 per 100 while gains increased 4.74. Opponent capture rate changed by −0.63 [−2.11, 0.84]. At 54 the same accounts won 49/80 naturally and 51/80 changed, +2.50 points [−12.84, 17.84]. The exploratory difference between those paired changes was 28.75 points [8.30, 49.20].

That is evidence of an advantage against this specific opponent at one size. It does not establish universal dominance or isolate a single cause. Conversions change protection, pressure, ordinary singles, legal movement and both drafts. Repeat with fresh accounts, other opponents and a controlled single count before proposing any starter guardrail.

A flip lead often accompanied a strong position. In the 75 launch Hold wins, 82/334 surviving sites contained a tile drafted by the other side. For 65 sites the last ownership change was a flip, for 23 it was recovery. Those are different measures. No launch control had 20 consecutive quiet moves or swaps without a pending or new Hold, capture or flip. Four games with both mechanics off had such a stretch at 18+ occupied sites. This screen supplies little evidence of a common launch fortress or unavoidable runaway. It cannot rule out rarer strategies or human exploitation.

[History and site counts](results/formations.csv) · [Additional counts and intervals](results/supplement.txt) · [Game outcomes](results/games.csv) · [Decision breakdown](results/decisions.csv) · [Side comparisons](results/sides.csv)
