# Spawn-exit V3/V4/V5 and extraction results

Light package: 150 games, minimax vs minimax, seed 300, release,
`--no-default-features`, `--pick search --search-profile exactplay`,
`--budget nodes:33000,iters:650 --no-depth-probe --jobs 4`,
`--pairings minimax:minimax,minimax:minimax --games 75`,
`--zag-mismatch sum`. Color-permuted twins use `--mirror-palette permute`.
SUM text and reconstructable JSONL are in this directory. Bots are
exactplay search/eval only; no spawn-exit or extraction tactics.

**Pick:** V3 (`exit-if-possible`) for the extraction game. It is the only
lever that shortens games and raises score-finishes without the V4/V5
turn-limit / quiet-stretch / occupancy-repeat stall.

## Phase 1: spawn-exit vs capture-e

`forced` is turns where spawn-exit was active and every legal action was
an exit MOVE/SWAP or EVACUATE. `evac/g` is tiles sent to the shared
graveyard by the V4/V5 rule (not captures). `center sit` is the share of
snapshots with the center occupied. `quiet_max_avg` is the mean, per game,
of the longest stretch of plies with no removal. `occ≥3` is games whose
occupancy hash repeated at least three times.

| cell | P1 W-D-L | turns med | score | lock | TL (draws) | opp-cap/g | self/g | center sit | forced/g | evac/g | quiet_max_avg | occ≥3 |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| capture | 65-16-69 | 134.0 | 63 | 43 | 41 (16) | 6.41 | 7.83 | 0.595 | 0 | 0 | 55.2 | 2 |
| V3 | 60-15-75 | **110.5** | **91** | 29 | **27 (15)** | **7.22** | 9.35 | 0.470 | 22.21 | 0 | **44.2** | 13 |
| V4 | 63-20-67 | 163.0 | 67 | **10** | 64 (20) | 6.52 | 7.78 | **0.333** | 24.75 | 3.06 | 66.5 | 33 |
| V5 | 62-25-63 | 177.5 | 73 | 9 | 62 (25) | 6.19 | 7.33 | 0.412 | 17.44 | 1.97 | 72.9 | 40 |
| capture perm | 95-2-53 | 66.0 | 114 | 31 | 5 (2) | 7.47 | 9.43 | 0.317 | 0 | 0 | 27.2 | 11 |
| V3 perm | 77-4-69 | 66.0 | 108 | 33 | 9 (4) | 7.33 | 10.13 | 0.263 | 17.64 | 0 | **24.0** | 28 |
| V4 perm | 72-15-63 | 108.5 | 100 | 7 | 32 (15) | 6.99 | 8.61 | **0.165** | 22.72 | 3.20 | 50.3 | 68 |
| V5 perm | 70-8-72 | 98.0 | 107 | 9 | 19 (8) | 7.25 | 8.83 | 0.174 | 18.16 | 3.53 | 46.6 | 76 |

TL (draws) uses the draw count from W-D-L. Some turn-limit games still
name a winner on score at the cap.

### Why V3

V3 is the only cell that moves the game *toward* a finish: median 110 vs
134, score wins 91 vs 63, turn-limits 27 vs 41, quiet stretches down.
The rule binds ~22 times per game (a real sortie obligation) but still
allows ADD when a triple is stuck, so it does not burn a turn on
EVACUATE. Self-captures rise (9.35 vs 7.83) because forced exits walk
into contact; that is messy, not a lockout farm.

V4 and V5 empty the diamond (occupied turns 25 and 18 vs V3's 77) and
cut center-sitting, which looks like anti-fortress on paper, but they
replace the fortress with a mill: median 163 / 177, 64 / 62 turn-limits,
quiet_max_avg 66 / 73, occupancy repeats 33 / 40. V4 dumps ~3 tiles per
game into the graveyard; V5's no-return plus that dump leaves the bots
SWAPping around the center (24.8 swaps/g, 13.5 of them on the center)
until the cap. Perm twins tell the same story: V4/V5 occupancy-repeats
explode (68 / 76 vs capture 11).

### Logs (seed 300, first seating)

All four open with the six forced diamond ADDs.

- **capture:** P1 ADDs 18, 17, 19 then MOVE 19→16 (inner ring) and 16→0.
  The diamond stays a depot: 23.3 ADDs/g onto own spawn, center occupied
  60% of snapshots. Game 300 ends locked-out on turn 85.
- **V3:** same opening, then P1 **MOVE 19→0** (outer tip straight to
  center) and P2 **MOVE 7→4**. Next P1 17→16, P2 5→24. Later P1 walks
  0→7 — onto P2's outer tip — which is a normal MOVE here and would be
  an extraction win under phase 2. Game 300 is a 70-ply score win 5–4.
  Spawn-exits/g stay ~19 (similar to capture); the difference is *when*
  they happen, not a new pathfinder.
- **V4:** P2 EVACUATEs node 6 on ply 12 (stuck inner), then both sides
  RECOVER. Evacuates hit every diamond node (18 and 6 most). Game 300
  still scores on turn 77, but the cell's median is 163 because the
  evacuate/recover loop shows up in other seeds (10300 is 195 plies).
- **V5:** the same evacuate on ply 12, then no MOVE/SWAP back onto the
  diamond. Game 300 and 10300 both hit the 200-ply cap. Midgame is
  center SWAP.

## Phase 2: extraction on V3

`--ruleset capture-extract` = capture-v3 + `--extraction-win on`.
Win by occupying the opponent's outer tip (P1→7, P2→19). Capture-score
still applies. Eval: terminal occupy is `WIN − ply`; a vacant tip with
an own neighbor is `WIN/8` (opponent `WIN/6`). No path search.
`first threat` is the first snapshot of that neighbor check (hop-on
extracts can skip it).

| cell | P1 W-D-L | turns med | score | lock | extract | TL | opp-cap/g | self/g | center sit | forced/g | quiet_max_avg | occ≥3 | first threat |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| extract | 74-0-76 | **28.5** | 19 | 11 | **120** | 0 | 3.15 | 4.13 | 0.186 | 9.01 | **13.9** | 15 | 25.0 (84/150) |
| extract perm | 83-0-67 | **44.0** | 63 | 26 | **61** | 0 | 5.63 | 7.26 | 0.121 | 12.01 | **13.4** | 23 | 30.9 (58/150) |

Zero draws, zero turn-limits, zero repetition ends. 120/150 mixed games
end by occupying the antipode; the color-permuted twin is a real mix
(61 extract / 63 score / 26 lock). Capture volume drops because games
are short, not because contact vanished.

### Logs

- **seed 300, 17 plies, P2 extraction.** Opening ADDs, P1 20→12 then
  18→0, P2 CLAIMs the center, then P2 walks 11→15→**19**. A short
  sortie, not a mill.
- **seed 10315, 10 plies, P1 extraction.** 19→10→6→**7**: a 1-ring
  hops the spine from its own outer tip through P2's inner onto P2's
  outer. Seven mixed games end in ≤10 plies; 56/150 in ≤20. That is the
  crown-runner shape, and the main degeneracy risk on mixed decks.
- **seed 302, 31 plies, P2 SWAP-extract.** P1 MOVEs onto 19 (own outer
  tip = P2's extract square). P2 **SWAP 22→19** and wins. 46/120 mixed
  extraction wins are SWAP, 74 MOVE. Destinations split 61× node 7 /
  59× node 19. Sitting on your fortress tip hangs the game.
- Dual occupy (draw) never fired in 300 extract games.

The perm twin is the healthier read: median 44, 17 games ≤20 plies,
score still wins 63. Extraction is a live race, not the only finish.

## Play

```
cargo run --release --no-default-features -p apa-kan -- --ruleset capture
cargo run --release --no-default-features -p apa-kan -- --ruleset capture-v3
cargo run --release --no-default-features -p apa-kan -- --ruleset capture-v4
cargo run --release --no-default-features -p apa-kan -- --ruleset capture-v5
cargo run --release --no-default-features -p apa-kan -- --ruleset capture-extract
```

Equivalent flags on capture-e: `--spawn-exit exit-if-possible`,
`--spawn-exit exit-or-graveyard`, `--spawn-exit exit-or-graveyard
--spawn-no-return on`, and `--ruleset capture-v3 --extraction-win on`.

Replay a cell: `APA_KAN_BENCH=target/release/apa-kan-bench
apa-kan/game/benchmark_results/spawn_exit/run_h2h.sh v3` (or
`extract`, `n2`, `streak`, `*_perm`).

Count/streak/step-on follow-up (n2/n3/n4/streak): see `EXTRACT_COUNTS.md`.
**Pick from that set: `capture-extract-n2`.**

Color-diversity bench on streak: see `COLOR_CAP_BENCH.md`.
**Pick: streak with `--bench-color-ring-cap 5` (cost cap 22 is slack).
Keep first-to-5; `--score-target 0` is a lockout mill (109/150 mixed).**

## Design decisions

- Spawn zone = `add_spawns` (team diamond under team spawn).
- SWAP is an exit iff a mover-owned spawn tile leaves the zone.
  Intra-zone MOVE/SWAP is not an exit.
- Several tiles on spawn: any legal exit of any of them satisfies the
  turn. V4 evacuates the stuck tile on the **lowest node id** into the
  **shared** graveyard; EVACUATE is not a capture (no points, no flip).
- V5 bans any MOVE/SWAP onto the *tile owner's* spawn, including
  swapping an enemy tile onto their diamond. ADD onto own spawn stays
  legal. FLIP can still change owner onto a spawn.
- Opening ADDs override spawn-exit. An opponent sitting on your diamond
  does not bind you.
- Extraction is occupy-the-node (MOVE, SWAP, or a surround-flip that
  grants ownership). You cannot ADD onto the opponent diamond, so ADD
  never extracts. Dual occupy after one action is a draw. Checked after
  flips, before elimination, so a last remaining enemy tile on the tip
  still extracts rather than eliminating.
- Eval is win-condition only: terminal occupy plus a vacant-tip
  graph-neighbor threat. No pathfinding.

## Open questions

- SWAP-extract is a cheap steal of a defender sitting on their own outer
  tip (38% of mixed extraction wins). Occupying your fortress tip *is*
  the opponent's crown-square, so this may be the intended anti-fortress
  punchline rather than a bug.
- Mixed-deck 10-ply hops (19→10→6→7) are race-degeneracy. The perm twin
  is much less so. A "must enter from a neighbor, no hop-on" clause
  would slow that without touching V3.
- V4/V5 were not re-benched *with* extraction. A destination might have
  rescued their mill; this PR did not check, because the owner asked for
  the spawn rule that already produced forward play without degeneracy.
- Dual occupy never happened; it is still coded as a draw.
