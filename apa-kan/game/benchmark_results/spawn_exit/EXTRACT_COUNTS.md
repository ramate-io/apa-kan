# Extraction-count variants (n2 / n3 / n4 / streak)

Light package, same as #124: 150 games, minimax vs minimax, seed 300,
release, `--no-default-features`, exactplay,
`--budget nodes:33000,iters:650 --jobs 4`, `--zag-mismatch sum`,
`--mirror-palette permute` twins. SUM not MAX. Reconstructable JSONL
in this directory. No bot tactics; eval is win-condition progress plus
a neighbor threat only when one more extract would win.

All six cells are capture-v3 (exit-if-possible) on the same diamonds.
Count and streak **remove** the extracted piece from play (not the
graveyard, not recoverable). First-occupy `capture-extract` does not
remove (the game is already over). Score target 5 and the 200-ply cap
still end games.

**Step-on.** An extraction counts only as `MOVE { from, to }` with `to`
the actor's antipodal tip (P1→7, P2→19) and `from` a graph neighbor of
`to` (`Board::neighbors`). Hops, SWAP landings, ADD, CONVERT, and
surround-flips do not score. Named n2/n3/n4 and streak-stepon use this.
Streak without step-on matches first-occupy: any occupy counts.

**Recommendation: `capture-extract-n2`.** Step-on kills the 10-ply hop
and SWAP-onto-tip races (0 SWAP extracts, 1 game ≤20 plies). Extraction
still decides 43/150 mixed games instead of becoming a sideshow. n3/n4
almost never extract-win. Streak without step-on ends more games by
extraction (81) but keeps SWAP extracts (63/341).

Color-diversity bench on streak: see `COLOR_CAP_BENCH.md`.

## Results

`ex/g` = scored extractions per game (removed pieces in count/streak).
`≤20` = share of games ending in at most 20 plies. `tip SWAP` = SWAPs
that involved a defender occupying their own outer tip. `resets` =
opponent extracts that broke a streak. `flips` = extract-score lead
changes P1↔P2.

| cell | P1 W-D-L | med | mean | extract | score | lock | TL | ≤20 | ex/g | opp-cap | self | center | quiet | occ≥3 | tip SWAP | resets | flips |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| extract | 74-0-76 | 28.5 | 34.1 | **120** | 19 | 11 | 0 | **56** | 0.80 | 3.15 | 4.13 | 0.186 | 13.9 | 15 | 0.49 | — | — |
| n2 | 66-4-80 | **88** | 95.7 | **43** | 78 | 22 | 5 | **1** | 0.96 | 6.52 | 8.81 | 0.391 | 33.8 | 18 | 0.94 | — | 5 |
| n3 | 74-3-73 | 100.5 | 104.6 | 20 | 92 | 29 | 7 | 1 | 1.03 | 7.06 | 9.47 | 0.416 | 35.8 | 24 | 0.82 | — | 5 |
| n4 | 68-4-78 | 104 | 109.3 | 14 | 90 | 32 | 12 | 1 | 1.16 | 7.05 | 9.39 | 0.432 | 38.3 | 23 | 0.72 | — | 9 |
| streak | 73-0-77 | **62** | 65.1 | **81** | 53 | 16 | 0 | 1 | **2.27** | 5.43 | 7.29 | 0.271 | 22.4 | 13 | 0.83 | **124** | 26 |
| streak-stepon | 70-2-78 | 89.5 | 96.5 | 40 | 82 | 22 | 4 | 1 | 1.05 | 6.61 | 8.88 | 0.398 | 34.1 | 18 | 0.91 | 36 | 12 |
| extract perm | 83-0-67 | 44 | 46.1 | 61 | 63 | 26 | 0 | 17 | 0.41 | 5.63 | 7.26 | 0.121 | 13.4 | 23 | 0.41 | — | — |
| n2 perm | 76-2-72 | 65 | 69.2 | **7** | 110 | 30 | 2 | 3 | 0.26 | 7.13 | 9.53 | 0.212 | 21.5 | 26 | 0.21 | — | 1 |
| n3 perm | 76-3-71 | 66 | 73.8 | **1** | 114 | 30 | 4 | 3 | 0.23 | 7.29 | 9.82 | 0.231 | 23.4 | 27 | 0.25 | — | 1 |
| n4 perm | 75-3-72 | 66 | 73.9 | **1** | 114 | 30 | 4 | 3 | 0.24 | 7.29 | 9.81 | 0.234 | 23.6 | 27 | 0.25 | — | 1 |
| streak perm | 79-1-70 | 56 | 62.1 | 17 | 90 | 40 | 1 | 3 | 0.99 | 7.09 | 9.19 | 0.161 | 17.2 | 33 | 0.37 | 49 | 5 |
| streak-stepon perm | 75-3-72 | 65 | 69.5 | 6 | 109 | 31 | 3 | 3 | 0.26 | 7.13 | 9.56 | 0.214 | 21.5 | 26 | 0.23 | 3 | 0 |

## Logs

**First-occupy extract.** Mixed: 74 MOVE + 46 SWAP onto 7/19. Seed 300 is
17 plies, P2 MOVE 15→19. 56/150 games ≤20 plies. One hop-on still
decides the game.

**n2 (step-on, first to 2).** All 144 extracts are MOVE (0 SWAP). Seed
10302 extract-win: P2 MOVE 17→19 (extract 1), later SWAP 22→19 does
*not* score, then MOVE 17→19 wins. Dist: 68 games with 0 extracts, 33
with 1, 36 with 2, 13 with 3 (split). Removing the piece does not empty
the board — center sit 0.39, capture volume like capture-e. Sorties
repeat when they happen; they do not auto-win.

**n3 / n4.** Same shape as n2, fewer extract finishes (20 / 14 mixed;
**1 / 1** perm). Extraction rate ~1.0–1.2/g never reaches 3 or 4 before
score 5. Quiet stretches and lockouts rise. Not a different game, just
a rarer side quest.

**Streak (no step-on).** 278 MOVE + 63 SWAP extracts. Seed 300: P2 MOVE
13→19 (streak 1) then SWAP 17→19 (streak 2, win) at ply 74. 124 resets
in 150 games (0.83/g) — back-and-forth exists, but 0 turn-limits and
median 62. Dist peaks at 2 extracts/g (58 games); one game hit 8. Not
an endless mill. SWAP still a cheap steal of a parked tip.

**Streak-stepon.** 158 MOVE, 0 SWAP. 36 resets. Profile is n2 with a
streak overlay: 40 extract wins vs n2's 43. No extra reason to pick it
over n2.

Perm twins make extraction much harder (color-permuted decks fight).
n2/n3/n4 perm extract-wins collapse to 7/1/1. Streak perm keeps 17 and
0.99 extracts/g, with 49 resets.

## Play

```
cargo run --release --no-default-features -p apa-kan -- --ruleset capture-extract
cargo run --release --no-default-features -p apa-kan -- --ruleset capture-extract-n2
cargo run --release --no-default-features -p apa-kan -- --ruleset capture-extract-n3
cargo run --release --no-default-features -p apa-kan -- --ruleset capture-extract-n4
cargo run --release --no-default-features -p apa-kan -- --ruleset capture-extract-streak
cargo run --release --no-default-features -p apa-kan -- --ruleset capture-extract-streak-stepon
```

Flags on capture-v3: `--extract-target 2 --extract-step-on on`,
`--extract-streak on`, `--extract-streak on --extract-step-on on`.

## Open questions

- n2 perm almost never extract-wins (7/150). If the perm twin is the
  fairness read, n2 is “capture-score with a rare sortie,” not a new
  objective.
- Streak SWAP extracts (18% mixed) are the same parked-tip steal as
  first-occupy. Step-on removes them; it also removes most extract wins
  on perm decks.
- Extracted pieces leave play with no graveyard. That did not open the
  board in a dramatic way (center sit *rises* vs first-occupy because
  games last longer).
