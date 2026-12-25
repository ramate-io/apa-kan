# Developed C, D, E and F on 200 matched drafts

**Keep corrected C in production. Playtest C against E first.** C delivered a pattern victory in 178 of 200 games and players faced 174 positions with exactly one saving reply. E made coordinated captures with ordinary rings possible while retaining C’s median peak of 14 occupied sites. The cost was 33 more lockouts and a 22-action increase in median length. D and F more often ended with a player unable to act than with a surviving formation.

This is the research branch for [#210](https://github.com/ramate-io/apa-kan/issues/210), [D](https://github.com/ramate-io/apa-kan/issues/211), [E](https://github.com/ramate-io/apa-kan/issues/212) and [F](https://github.com/ramate-io/apa-kan/issues/213). **Do not merge.** [#221](https://github.com/ramate-io/apa-kan/pull/221) already shipped C to main. These are automated games. No one has rated the experience in this study.

[Full tables by palette and pooled](TABLES.md) · [Definitions, denominators and intervals](METRICS.md) · [Game-by-game index](scored.verified.jsonl) · [Audit commands](#how-to-audit-the-run)

## Results

Each row covers 100 standard and 100 P2-permuted games. P1’s decisive fraction excludes draws. The pooled 95% intervals conservatively account for the two palettes sharing a seed. Each game contributes one terminal reason.

| Cell | P1 W/D/L | P1 decisive, 95% interval | Hold | Lockout | Elimination | Repetition | 200 actions | Length median / p90 |
|---|---|---|---:|---:|---:|---:|---:|---:|
| C | 100/2/98 | 50.5% [40.9, 60.1] | 178 | 20 | 0 | 0 | 2 | 65 / 112 |
| D | 94/10/96 | 49.5% [39.7, 59.3] | 88 | 99 | 3 | 1 | 9 | 82 / 140 |
| E | 91/9/100 | 47.6% [38.0, 57.4] | 137 | 53 | 1 | 0 | 9 | 87 / 147 |
| F | 95/4/101 | 48.5% [38.9, 58.2] | 27 | 169 | 0 | 0 | 4 | 65 / 117 |

P1 won 54 of C’s standard games and 46 of its permuted games. The permutation changes P2’s colors and leaves both seats in place. All four intervals include 50%. These results leave meaningful seat effects possible.

| Cell | Games forming | Median first formation¹ | Holds broken / answered | Only one defense, played | Peak sites / outside² | Flips per game | Games with ≥2 mutual removals³ |
|---|---:|---:|---:|---:|---:|---:|---:|
| C | 189 | 49 | 307 / 485 | 174 | 14 / 10 | 2.67 | 129 |
| D | 101 | 60 | 71 / 159 | 41 | 13 / 8 | 0.55 | 186 |
| E | 159 | 61 | 124 / 261 | 83 | 14 / 10 | 0.66 | 179 |
| F | 37 | 59 | 31 / 58 | 19 | 10 / 7 | 0.17 | 170 |

¹ Among games with an announcement. ² Separate medians for peak occupancy and peak outside the current owner's home. ³ At least two actions each removing tiles of both owners.

C had 486 announcements. One ended without a reply and the bots broke all 307 breakable Holds. They also found every unique defense in the other cells. This is a demanding baseline for human defenders. C had 25 wins with multiple surviving families and wins involving all six families. D and E each had wins across all six but no multi-family wins. F had no surviving Long Crescent. The [family table](TABLES.md#family-counts) separates masks from victories.

## What changed in play

| Cell | Casualties per game | Friendly / opposing | No adjacent or receiving zag or bead | Capture actions per game | Mutual actions per game | RECOVER actions per game |
|---|---:|---:|---:|---:|---:|---:|
| C | 9.38 | 4.35 / 5.03 | 0.00 | 5.36 | 3.20 | 3.93 |
| D | 18.52 | 7.98 / 10.54 | 4.75 | 10.16 | 6.96 | 8.74 |
| E | 17.46 | 6.97 / 10.49 | 2.86 | 10.55 | 5.56 | 7.84 |
| F | 14.27 | 6.96 / 7.30 | 3.56 | 7.38 | 5.50 | 7.14 |

Friendly and opposing are relative to the acting player. A removal attributed to an ordinary actor can still involve a neighboring special ring. C had 2.87 such casualties per game but zero without any zag or bead at the receiver or its neighbors. Flips change ownership and are counted separately. The full tables split victims by seat, multiple removals on one turn, FIFO arrivals, discards, final queue and recoveries.

**C gives more opportunities to assemble and defend formations.** Normal and fulfilled braid matches protect pieces. Ordinary failures add no pressure. C had the most announcements, broken Holds and flips, plus the earliest median first formation. Even here, 20 games ended in lockout with material remaining and 31 featured at least 12 consecutive quiet moves or swaps.

**D makes single-enemy contact dangerous.** Charging ordinary failures only between opponents nearly doubled casualties, adding 9.14 per game versus C (paired 95% interval 7.82 to 10.46). The mutual trade count rose by 3.75 actions per game. In 21 games a mutual trade occurred in the first 12 actions, versus 11 for C. A friendly tile died on 309 of 5,306 D ADDs, versus 263 of 4,187 C ADDs. D had more such losses in total, with a slightly lower fraction per ADD. Its Hold rate fell 45.0 percentage points versus C (36.8 to 53.2 points lower).

**E rewards a second attacker.** Count distinct adjacent enemies of each receiver after displacement and before removal. Keep D’s hostile pressure only at two or more. Compared with D, E raised the Hold rate by 24.5 points (15.3 to 33.7), reduced lockouts by 23.0 points (13.4 to 32.6) and reduced mutual trades by 1.40 actions per game. It still trailed C by 20.5 points in Holds (13.4 to 27.6 lower). Both palettes show the same ordering. E reached C’s median peak occupancy but made far fewer flips. Players may find the additional captures worth the slower formation play.

**F restricts deployment and movement.** Suppressing ordinary matches and applying active failures to either owner changed the opening in 197 of 200 games versus C. D differed in 118, E in 71. The first six actions count both choices and effects. F lost at least one otherwise legal C ADD at 9,912 of 13,998 played starts and a MOVE at 536. It lost support on 695 of 36,080 owned multi-ring origin observations. D and E lost none. F’s median length matched C’s even though most games ended with no legal action. Its Hold rate fell 75.5 points (68.9 to 82.1 lower).

### Opening and lockout diagnosis

| Cell | Suicide bans / candidate ADDs | Games with opening stalls | Lock action median / p90 | Locks by action 12 | ADD blocked by empty bench / full home / suicide | C ADD or MOVE available at lock |
|---|---:|---:|---:|---:|---:|---:|
| C | 45,314 / 117,229 (38.7%) | 3 | 96.5 / 158 | 2 | 8 / 2 / 10 | 0 |
| D | 58,543 / 137,486 (42.6%) | 2 | 89 / 141 | 1 | 46 / 2 / 51 | 22 |
| E | 51,975 / 133,987 (38.8%) | 2 | 111 / 148 | 2 | 28 / 0 / 25 | 1 |
| F | 96,072 / 160,086 (60.0%) | 9 | 65 / 116 | 5 | 41 / 7 / 121 | 98 |

All 800 games completed both opening obligations. Stalls forced temporary changes of action. Every lockout left material on the board or bench. The ADD column reports the first obstacle at the terminal position. Simultaneously, F had 468 unsupported multi-ring origins at lockout, 23 of which C would support. The escape column compares legal actions in the same stranded position. It cannot say how often C would reach that position.

### Same-position diagnostics

Hold the post-placement board fixed, before removals or flips. Change only the contact channels. These counts describe immediate effects on the positions each bot actually chose. They do not simulate an alternative game.

- D caused 2,105 additional casualties versus scoring its own positions under C. On 764 of 16,090 contact actions (4.75%) D lost an additional friendly piece or more. E did so on 370 of 16,787 (2.20%), F on 641 of 12,571 (5.10%).
- On E’s boards, 6,218 of 20,752 receivers exposed to an enemy had two or more distinct enemies. The gate enabled 4,087 of 10,943 receivers with an ordinary hostile failure (37.35%). E added 1,425 casualties beyond C, 1,103 with exactly two enemies. It spared 3,229 receivers that D would remove. Among ordinary-only enemy casualties that survive C, 417 in E had at least two attackers, versus 118 on D’s own boards. Parallel arcs count separately for pressure and once for adjacency.
- On F’s boards, C would remove 1,202 tiles. Withdrawing ordinary matches first added 186. Enabling ordinary failures next added another 1,465, reaching 2,853. This order assigns interactions to the second step.

## Trace review

Line numbers refer to the decompressed [scored recordings](scored.jsonl.gz). Sites and bench indices are zero-based. Actions are one-based. These examples illustrate the mechanisms above. Only the opening board and draft are guaranteed to match across cells.

**An ordinary game with a single saving move · 90400 permuted, lines 5–8.** C lasted 61 actions. P2 moved 3→1 on action 38 for Long Crescent at 0, 1, 2, 4, 9. P1 found the only defense, swapping 16↔0. P2’s ADD at 6 then cost both pieces at 0 and 6. Site 1 flipped to P2 on action 46. P2’s swap 9↔0 on 60 formed Fan at 0, 1, 3, 21, which survived P1’s swap 9↔8. E also finished with a P2 Fan, at 77. D and F locked P1 out at 40 and 30. At F’s lock all eight ADDs were banned and all three multi-ring origins lacked support. Under C on that exact board, P1 could ADD bench 3 at 17 or MOVE 20→21.

**The second enemy cuts both ways · 90413 standard, lines 105 and 107.** The openings agree through six actions. E’s action 16 moved 4→24. The lone enemy at site 23 would have died under D. On 17 P1 swapped 23↔24. Each receiver then faced two enemies. Both died, including P2’s piece at 23 with no incident zag or bead. Both survive C scoring on the swap snapshot. In the actual C game the bots chose ADDs at 5 and 18 at those turns. P1 won by Long Crescent at 90 in C and Twins at 68 in E.

**Coordinated removal and a sacrificial defense · 90467 standard, lines 537 and 539.** E’s P2 swapped friendly singles at 9 and 11 on action 18, removing P1 at 10. Site 10 faced three enemies. Sites 9 and 11 each faced one and survived. D would have removed all three, C none of these three. On 80 P2 completed Long Crescent at 0, 2, 3, 22, 24. The only saving reply was P1’s swap 19↔22. P1’s piece went to the FIFO but the exact formation was broken. P2 regrouped for Twins on 3, 18, 22, 24 at 86 and survived the reply. C diverged at action 6 and finished at 57 with both Twins and Double Triangle surviving for P2.

**Early trade · 90447 standard, lines 377–378.** D moved P2’s piece 6→0 at 10. P1’s ADD to 18 immediately removed both the attacker and P2 at 0. Neither dies under C on that snapshot. D had eight mutual actions, peaked at 12 sites and ended in a P1 lockout win on 81. C’s turn 11 ADD at 20 cost nothing on the board. C had three mutual actions, peaked at 17 and ended in P2’s Long Crescent win on 73.

**Temporary stall and a long draw · 90489 standard, lines 713–714.** Both C and D had all 18 placements banned at action 5 and played a MOVE. C ultimately reached 14 occupied sites and a P1 Long Crescent win at 82. D peaked at eight. After RECOVER at 21, all 179 remaining actions were MOVEs with no casualty, flip or Hold. Every one of those decision points had candidate placements, all suicide-banned. D drew at the 200-action cap. This was the longest quiet run, far above D’s median of six.

**A lost ADD on identical boards · 90493 standard, lines 745 and 748.** The first five pieces and sites were identical. At action 6 P2 in C added tile 3264694496 from bench index 4 at site 6. F’s telemetry lists that exact placement as lost. F barred 10 of 18 options and used index 1 at 8. C peaked at 15 sites and P1 held Long Crescent and Crown at 86. F peaked at nine and locked P1 out at 66.

**Withdrawing protection · 90411 standard, lines 89 and 92.** In F, P2’s swap 16↔17 on 34 removed P1 at 0. That tile also dies with both ordinary channels silent and survives under C. Withdrawing matches alone sufficed here. C played 1→8 instead and P1 won with Fan at 96. In F, P1 won by lockout at 65.

## What to playtest

Start with counterbalanced C/E sessions using identical drafts and swapped seats. Include the 90467 E swap and defense as explain-back exercises and the 90400 C Fan sequence as a comparison. Ask players to predict which pieces disappear, identify the pending exact sites, and find the saving reply before showing legal highlights. Record prediction errors, time to spot a defense, stalls, perceived agency after a trade, session length and preference. Then allow players to draft for each rule to test the bias introduced by fixed C picks. Keep D and F for short diagnostic positions if players want to explore why a trade or lockout happened.

## Scope and validation

Development started from [the verified production merge](https://github.com/ramate-io/apa-kan/commit/9e12317a663b9c93afb39897562be123fe1edfce). The [frozen experiment](https://github.com/ramate-io/apa-kan/commit/00ea69321102c1e1bcc01121e60dfd2047a8143f) routes all cells through one engine. Only the normal and braid channels change. A signature ADD removes no sites under C, 17 and 18 under D, 17 under E, and 17, 18 and 20 under F. The shared build passed 498 release core tests including 12 study fixtures and 132 headless client tests. The reporting suite passed eight tests.

- Corrected C generated one mixed same-deck collection pair and ordered 7+4 search picks per seed/palette. Zero color drift, ring weights 10/3/1, emblem weights 200/1/1/1/1, Developed, SUM zags and all production constraints remained fixed. No failed setups, repairs, resamples, dropped games or replacements. The earlier #178 results contribute zero games.
- Exactplay minimax on both seats used 33,000 nodes and 650 iterations with no depth probe or per-cell tuning. Minimax uses the node budget. 63,635 of 64,499 actions reached it, with no zero-depth decisions or fallbacks. Mean completed depths were 4.87, 5.38, 4.94 and 6.04 for C through F. A fixed budget can favor rules with fewer legal choices.
- A four-worker global pool took 143.863 seconds for smoke with pre-recorded production logs and 4,929.203 seconds for scored play, including first replay, draft regeneration and archiving. [Archive verification totals](verification.txt) cover a separate pass. Seed 90300 supplied the eight separate smoke games. Seeds 90400–90499 supplied 800 scored games in 200 complete matched groups. A fresh pass over the packaged archives regenerated all 202 drafts and verified all 64,499 scored and 875 smoke actions again.
- Paired intervals use a delete-one-seed jackknife retaining both palettes together. They quantify seed variation under this policy. The comparisons are exploratory. C-selected drafts, evaluation quality, rare events and lack of human ratings limit inference.

## How to audit the run

[Protocol](protocol.json) pins the source revisions, executable hashes, seed grid and work limits. [Runs](runs.jsonl) records the wall time, compiler, CPU, quota, memory and validation counts. [History](history.json) names the 25 input revisions and 303 historical benchmark blobs scanned before freezing. The scan found neither the smoke seed nor any scored seed in the inspected seed fields. It covers repository archives, including #178, and cannot rule out unrecorded use elsewhere.

- [Scored recordings](scored.jsonl.gz) and [per-game digests](scored.verified.jsonl) have the same order. Each record includes the full setup, ordered actions, outcomes, surviving sites, position diagnostics and lockout snapshot when applicable. [Machine-readable comparison](comparison.json.gz) includes the trace index and paired estimates.
- [Smoke recordings](smoke.jsonl.gz), [digests](smoke.verified.jsonl) and [tables](SMOKE.md) are separate. The C logs matched the complete merged-main outputs on [standard](production-standard.jsonl) and [permuted](production-permuted.jsonl), including search counters. The smoke validator also rejected ten altered inputs covering identity, budget, picks, legality, result, diagnostics, truncation and surviving sites.
- Replay regenerates the seeded C draft, validates picks and caps, then folds the recorded actions through the selected engine. It checks legality, effects, pending and surviving masks, result, regenerated diagnostics, and byte equality. The manifest covers the recording, draft, opening and action trace. Minimax counters are logged observations. Replay checks their budget and consistency without choosing moves again. Repeating the search is a separate operation.

Start in the repository root on the report branch. Use Rust 1.95.0, Python 3.10+ and Bash. The branch's headless CLI is specific to this study. The production game and its commands live on main.

```bash
set -eu
study=apa-kan/game/benchmark_results/developed_210
report="$PWD/$study"
(cd "$report" && sha256sum -c SHA256SUMS && python3 -B -m unittest test_summarize)
work="$(mktemp -d)"
main=9e12317a663b9c93afb39897562be123fe1edfce
experiment=00ea69321102c1e1bcc01121e60dfd2047a8143f
git worktree add --detach "$work/study" "$experiment"
export CARGO_TARGET_DIR="$work/target"
build=(cargo build --locked --release --no-default-features -p apa-kan --bin apa-kan-bench)
(cd "$work/study" && "${build[@]}")
cp "$CARGO_TARGET_DIR/release/apa-kan-bench" "$work/runner"
python3 -B "$report/verify.py" --binary "$work/runner" --jobs 4
python3 -B "$report/summarize.py" "$report/scored.jsonl.gz" --json "$work/new.json.gz" > "$work/TABLES.md"
cmp "$report/TABLES.md" "$work/TABLES.md"
```

To inspect one game, set its seed, palette and cell. Line numbers start at one and follow seed, standard then permuted, C through F.

```bash
python3 - "$report" 90400 standard C <<'PY'
import gzip, json, sys
folder, seed, palette, cell = sys.argv[1:]
i = 8 * (int(seed) - 90400) + 4 * (palette == 'permuted') + 'CDEF'.index(cell)
with gzip.open(folder + '/scored.jsonl.gz', 'rt') as f:
    row = next(json.loads(line) for j, line in enumerate(f) if j == i)
for action, diagnostics in zip(row['log']['actions'], row['telemetry']):
    print(action, diagnostics)
print(row['log']['end'], row['lock'])
PY
```

### Reproduce the search from scratch

Use the variables above and a fresh output path. This optional step repeats the full workload. Keep the checkout and both executable files fixed between stages. Local binary hashes can vary with the build environment. The runner records them anew and refuses configuration changes within a run.

```bash
git worktree add --detach "$work/main" "$main"
(cd "$work/main" && "${build[@]}")
cp "$CARGO_TARGET_DIR/release/apa-kan-bench" "$work/production"
cd "$work/study"
args=(--main-sha "$main" --binary "$work/runner" --production "$work/production" --out "$work/run" --jobs 4)
python3 -B "$study/run.py" smoke "${args[@]}"
python3 -B "$study/check_replay.py" --binary "$work/runner" --out "$work/run"
python3 -B "$study/run.py" scored "${args[@]}"
cmp "$report/scored.verified.jsonl" "$work/run/scored.verified.jsonl"
```

After an interruption, rerun the same incomplete stage with the same arguments. It validates existing files, plays only missing IDs and retains failures by seed and palette. A divergence requires investigation. Do not replace a seed.
