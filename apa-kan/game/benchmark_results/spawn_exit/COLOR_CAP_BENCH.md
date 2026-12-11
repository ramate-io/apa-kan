# Color-diversity bench on capture-extract-streak

Light package, same as #124: 150 games, minimax vs minimax, seed 300,
release, `--no-default-features`, exactplay,
`--budget nodes:33000,iters:650 --jobs 4`, `--zag-mismatch sum`,
`--mirror-palette permute` twins. SUM not MAX. Reconstructable JSONL
in this directory. No bot tactics.

Both cells are `capture-extract-streak` (V3 spawn-exit, two extractions
in a row, extracted piece removed from play). Score 5 and the 200-ply
cap still end games.

| cell | bench restriction |
|---|---|
| streak | `--bench-ring-cap 17` (raw `n_rings`; emblems ignored) |
| streak-color | `--bench-ring-cap 0 --bench-color-ring-cap 5 --bench-cost-cap 22` |

**Color cap:** at most 5 rings of any one color on the 11-tile bench.
Emblem cost does not count toward any color.

**Cost cap:** sum of `Tile::cost()` ≤ 22. Cost is `n_rings + emblem.cost()`
floored at 0 (Crescent/Zs/Blocker +1, Rosette −1). `RING_TYPE_CAP` (6 per
non-normal type) is unchanged.

Collection sampling **zeros color-drift** when the color cap is on.
Default drift 160 otherwise collapses a 27-tile collection onto one
color, so a legal 11-subset cannot exist.

**Recommendation: keep the color cap on streak; the cost cap is slack.
Keep first-to-5 capture-score as the closer — `--score-target 0` is a
lockout mill, not an extraction duel.**
Max-5-per-color is tight (298/300 benches sit at 5) and is what actually
spreads the bench (2.76 → 4.55 colors, entropy 1.04 → 2.00). Cost 22
never binds (mean cost 16.8, 0 cost skips). Extraction wins drop 76 → 28
mixed because mono-color hop corridors are gone; score takes over (47 →
89). Streak still happens; it is no longer the main finish. No picker
failures.

## Results

Reference streak numbers are this re-run (paired with the new SUM
`# bench_caps` line), not the earlier EXTRACT_COUNTS.md cell.

| cell | P1 W-D-L | med | mean | extract | score | lock | TL | ≤20 | ex/g | opp-cap | self | center | quiet | occ≥3 | tip SWAP | resets | flips |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| streak | 84-1-65 | 64 | 69.0 | **76** | 47 | 24 | 2 | 2 | **2.31** | 5.43 | 7.49 | 0.271 | 24.3 | 18 | 0.65 | **137** | 27 |
| streak-color | 72-2-76 | 60 | 66.8 | **28** | **89** | 29 | 4 | 2 | 1.35 | 6.35 | 8.69 | 0.184 | 21.4 | 20 | 0.39 | 78 | 8 |
| streak perm | 70-1-79 | 58 | 63.8 | 18 | 88 | 42 | 1 | 3 | 0.96 | 6.98 | 9.26 | 0.154 | 17.7 | 27 | 0.33 | 42 | 4 |
| streak-color perm | 70-0-80 | 62 | 62.9 | 21 | 98 | 30 | 0 | 4 | 0.95 | 6.85 | 9.58 | 0.166 | 19.1 | 33 | 0.31 | 33 | 3 |
| streak-color `--score-target 0` | 69-1-80 | **81** | 84.8 | 34 | **0** | **109** | 3 | 3 | 1.80 | 8.84 | 8.87 | 0.331 | 22.9 | 33 | 0.48 | 117 | 13 |
| streak-color noscore perm | 77-1-72 | 76.5 | 78.6 | 32 | **0** | **115** | 1 | 3 | 1.35 | 8.79 | 8.97 | 0.296 | 20.8 | 26 | 0.47 | 64 | 12 |

## Bench composition (per 11-tile bench, n=300)

`tight` = benches sitting at the cap. `skips` = greedy-picker candidates
rejected for that cap during the 7+4.

| cell | rings | cost | emblems | max color | colors used | entropy | color tight | cost tight | color skips | cost skips |
|---|---|---|---|---|---|---|---|---|---|---|
| streak | 16.69 | 16.81 | 0.25 | **11.36** | **2.76** | **1.04** | 0 | 0 | 0 | 0 |
| streak-color | 16.65 | 16.78 | 0.23 | **4.99** | **4.55** | **2.00** | **298** | 0 | **3238** | 0 |
| streak perm | 16.69 | 16.81 | 0.27 | 11.05 | 2.77 | 1.07 | 0 | 0 | 0 | 0 |
| streak-color perm | 16.67 | 16.80 | 0.22 | 4.99 | 4.55 | 2.00 | 298 | 0 | 3240 | 0 |

Per-color ring means on the picked bench:

| cell | green | blue | orange | pink | teal | maroon |
|---|---|---|---|---|---|---|
| streak | 5.45 | 5.63 | 4.49 | 0.61 | 0.41 | 0.10 |
| streak-color | 4.72 | 4.81 | 4.78 | 1.11 | 1.10 | 0.12 |

Color-cap benches still prefer the three commons, but they cannot dump
11 rings into one of them. Pink/teal roughly double. Maroon stays rare.

## Logs

**Streak (ring-cap 17).** Mixed: 287 MOVE + 60 SWAP extracts. Dist peaks
at 2 extracts/g (53 games); 16 games with 0. Seed 300: P1 MOVE 13→7
(streak 1) then SWAP 8→7 (streak 2, win) at ply 26. Same cheap
parked-tip SWAP as first-occupy. 137 resets — back-and-forth, not a mill
(2 turn-limits, median 64).

**Streak-color.** Mixed: 182 MOVE + 20 SWAP extracts (SWAP extracts drop
by 2/3). Dist: 54 games with 0 extracts, 33 with 1, 39 with 2. Seed 300
is a 73-ply **score** 4–5: P1 MOVE 23→7 at ply 15, P2 MOVE 13→19 at 52
(reset), nobody gets the second. Extract-win seed 302: P1 at 33, P2
reset at 88, P2 MOVE 24→19 wins at 93. Sorties still happen; one hop-on
no longer decides the game because the bench is no longer a mono-color
corridor. Capture volume rises (opp-cap 6.35, self 8.69) — more color
matching and mismatching, as intended. No degenerate mill (4 TL, occ≥3
= 20, similar to the reference). Picker always produced a legal 11.

Perm twins: extraction stays rare either way (18 vs 21). Color cap does
not collapse streak on permuted decks; it also does not rescue it.

## Score win off (`--score-target 0`)

Same color-cap streak, first-to-5 **disabled**. Captures still remove
tiles; turn-limit still compares scores; lockout still ends games.
Eval drops the capture-score progress term (`eval_capture_score *
(my − opp)`), so the bot is not hunting a dead “about to hit 5”.

**Do not ship this.** Extraction does not become the game. Lockout does
(109/150 mixed, 115/150 perm). Extract wins only rise 28 → 34 mixed and
21 → 32 perm. Median length 60 → 81. Mean capture scores 4.40 / 4.44
mixed — they *were* finishing at 5; without that closer they grind until
someone has no legal action. 92/150 mixed games reach 5+ captures anyway;
64 of those still lock out.

**Logs (mixed).** 241 MOVE + 29 SWAP extracts (vs 182 + 20 with score-on).
Dist: 31 games with 0 extracts, then 41 / 37 / 20 / 12 / 7 / 2 at 1–6.
Seed 300: 98-ply **lockout** P2, scores 4–2, six tip occupations that
reset each other (P1 SWAP 10→7, P2 MOVE 13→19, …). Seed 301 is the
extract-win example: P1 two-in-a-row at ply 48 after a reset. 91 of 109
lockouts had at least one extract on the way — sorties happen, they do
not close.

**Perm.** Same mill (115 lock, 32 extract, 1 TL). Seed 300 *does* extract-win
at 62 (P1, scores 2–3) — the perm twin is not worse for extraction here,
it is still a lockout game. Center sit 0.166 → 0.296.

## Play

```
cargo run --release --no-default-features -p apa-kan -- --ruleset capture-extract-streak
cargo run --release --no-default-features -p apa-kan -- --ruleset capture-extract-streak --bench-ring-cap 0 --bench-color-ring-cap 5 --bench-cost-cap 22
cargo run --release --no-default-features -p apa-kan -- --ruleset capture-extract-streak --bench-ring-cap 0 --bench-color-ring-cap 5 --bench-cost-cap 22 --score-target 0
```

## Open questions

- Cost cap 22 never binds under ring weights 10,3,1 (mean 16.8 rings).
  Lower it (e.g. 18) if emblem cost should actually constrain the pick,
  or drop it and keep only the color cap.
- Generation zeros color-drift when the color cap is on. That is required
  for a legal 11-subset; it also means the 27-tile collection is a
  different deal, not only a different 7+4 from the same 27.
- SWAP-extract is reduced (60 → 20) but not gone. Streak still allows
  any occupy, including SWAP onto a parked tip.
- `--score-target 0` does not make streak the main finish. It replaces
  score-at-5 with lockout. Keep first-to-5.
