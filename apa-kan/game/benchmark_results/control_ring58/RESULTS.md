# control-ring58 light package

Capture-e movement plus live control, with the control set moved to the eight
outer-ring tips (`--ruleset control-ring58`). Baseline is the same movement
package on the original 5-of-9 center+inner set (`--ruleset control-capture`).
Rules: `RULES.md`. Replay: committed JSONL in this directory.

Light package: 150 games, minimax vs minimax, seed 300, release,
`--no-default-features`, `--pick search --search-profile exactplay`,
`--budget nodes:33000,iters:650 --no-depth-probe --jobs 4`,
`--zag-mismatch sum`, `--pairings minimax:minimax,minimax:minimax --games 75`.
Color-permuted twins use `--mirror-palette permute`. Report is SUM (not MAX).

```bash
apa-kan/game/benchmark_results/control_ring58/run_h2h.sh ring58
apa-kan/game/benchmark_results/control_ring58/run_h2h.sh ring58_perm
apa-kan/game/benchmark_results/control_ring58/run_h2h.sh capture
apa-kan/game/benchmark_results/control_ring58/run_h2h.sh capture_perm
```

Wall clock (jobs=4, sequential cells): ring58 29 min, ring58 perm 32 min,
control-capture 32 min, control-capture perm 42 min.

## Results

`ctl` = `EndReason::Control` (objective). `LO` = lockout. `TL` = turn-limit
games (all 0 here). Quiet = longest run of plies with no capture or CLAIM.
Center/inner occupancy is the share of snapshots where that side has a tile
on the center / on any inner-ring node. `win/lose C` is that occupancy for
the winner vs the loser on decided games.

| cell | P1 W-D-L | med turns | ctl / LO / other | TL | opp-caps/g | self/g | quiet mean/max | vis≥3 / occ≥3 | center occ P1/P2 | inner occ P1/P2 | win/lose C | r(Δcenter, outcome) |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| control-ring58 | 77-0-73 | 55.5 | **116** / 32 / 2 | 0 | 6.45 | 6.41 | 19.6 / 59 | 0 / 8 | **0.081 / 0.079** | 0.549 / 0.518 | 0.089 / 0.065 | 0.14 |
| control-ring58 perm | 80-0-70 | 80.5 | 79 / 69 / 2 | 0 | 10.23 | 10.06 | 17.5 / 92 | 0 / 8 | **0.064 / 0.059** | 0.532 / 0.528 | 0.086 / 0.032 | 0.41 |
| control-capture | 76-0-74 | 47.0 | **111** / 34 / 5 | 0 | 6.48 | 6.09 | 19.0 / 72 | 0 / 5 | **0.245 / 0.254** | 0.859 / 0.851 | **0.351 / 0.177** | **0.51** |
| control-capture perm | 70-1-79 | 75.5 | 64 / 81 / 5 | 0 | 10.33 | 9.74 | 16.9 / 73 | 1 / 12 | **0.142 / 0.171** | 0.765 / 0.762 | **0.241 / 0.084** | **0.55** |

`other` is elimination + low-value + repetition. Cascade checkpoints among
control wins (target 5 / 4 / 3 / 2): ring58 97/5/9/5, ring58 perm 42/7/19/11,
control-capture 97/5/7/2, control-capture perm 42/5/7/10. Almost every
control win is a hold, not an immediate unique-holder drop.

Center SWAP rate: ring58 0.45/g, ring58 perm 0.41/g, control-capture **4.39/g**,
control-capture perm **2.75/g**. Destination mix of ADD/MOVE/SWAP/CONVERT:

| cell | dest% center | inner | spawn | outer | MOVE outer→outer /g | ADD onto outer /g |
|---|---|---|---|---|---|---|
| control-ring58 | 4.9 | 19.8 | 28.3 | **47.0** | **5.55** | 6.09 |
| control-ring58 perm | 5.2 | 23.6 | 28.8 | **42.4** | **6.68** | 6.86 |
| control-capture | **13.5** | **38.4** | 27.5 | 20.6 | 2.21 | 5.38 |
| control-capture perm | **11.6** | **35.2** | 28.5 | 24.6 | 3.49 | 6.64 |

## Center-sitting verdict

On the original 5-of-9 set, occupying the center is a winning plan: ~25% of
snapshots have a tile there, winners sit it about twice as often as losers
(0.35 vs 0.18), and P1-minus-P2 center share correlates with the result at
r≈0.51. Inner occupancy is ~85%. Center SWAP is a fight (4.4 per game).
The center is a fortress.

On 5-of-8 outer-ring control, that camp dissolves. Center occupancy drops to
~8% (perm ~6%), the winner/loser gap is small (0.089 vs 0.065), and the
correlation is weak (r=0.14; perm 0.41 only because the rare center visits
are transit captures, not a hold). Inner occupancy is ~53%, which is the
team-spawn diamond (each diamond includes one inner node), not a 5-of-9
camp — and sitting inner slightly *anti*-correlates with winning. Pieces
spend nearly half their landings on the outer tips and hop tip-to-tip
(~5.6 MOVE outer→outer per game).

## Qualitative log notes (sample of reconstructable JSONL)

Openings on both rulesets start in the team diamond: P1 ADD 18 (inner) then
19 (outer tip in-zone); P2 ADD 6 then 7. After that they diverge.

**control-ring58 sorties.** Seed 307 (P2 control in 46): after the diamond
ADDs, P1 hops 17S→15O and P2 walks the ring 10O→13O; the finish is a SWAP
fight on the tips (4O↔24O, then 5S→4O) and P2 ends on five outer nodes
(4, 7, 10, 13, 24). Seed 10310 (P1 control in 35): P1 chains 19O→15O then
17S→13O, P2 answers 8S→13O (a capture) and 5S→24O; P1 closes by swapping
onto 24O with five tips (13, 15, 19, 22, 24). Counterplay is ring-local:
SWAP along the tips, RECOVER to restock, MOVE through a spawn to the next
petal. Center is a one-ply capture lane (MOVE onto 0, take the fight, leave),
not a camp.

**control-capture fortress.** Seed 307 (P1 control in 35): P1's first
non-ADD is 19O→0C; both sides SWAP onto the center; P1 ends on center +
four inners. Seed 10311 (P1 control in 59): 19O→0C on ply 5, then inner
fills (3I, 12I, 16I, 18I, 21I) while P2 tries 7O→1I. Seed 10310 is a long
inner pile-up, finished by 14S→12I onto the 5-of-9 set. Outer tips are
on-ramps to the middle.

Permuted twins are bloodier (≈10 captures/g vs ≈6.5) and lock out more
often, but the geography stays: ring58 still lives on the tips, 5-of-9
still camps the middle.

## Design questions decided

1. **Holding is occupancy, not a new claim action.** Live control already
   means "occupy k of the set for t consecutive own turns" (t=1). CLAIM
   stays the capture action.
2. **Cascade stays on** (5→2 as max material drops), same as live control.
   Most ring58 wins are still at target 5 (97/116); perm drops further.
3. **Capture-e movement package in full** (1-1-1-1, team spawn, graveyard,
   routing E, L1/L3, cap 17, surround-flip, strict suicide-add, 2-ply
   no-return, no-immediate-return, repetition-ends). Repetition resolves
   by capture score, which stays 0–0 under a control objective, so a
   threefold is a draw (one perm 5-of-9 game did that).
4. **Two outer tips sit in the team diamonds** (P1 node 19, P2 node 7), so
   each side can ADD onto one control point; the other six need a MOVE.
   That is geometry, not a special spawn rule.
5. **Eval is the existing `control_count` race-score term** plus geometry
   bonuses only on nodes in the configured set (`eval_inner_ring` reused
   for outer tips; `eval_center_occ` off when the set excludes the center).
   No pick/order biases or scripted "go to the ring" hints.
6. **`--control-set` / `--control-n` are flags.** The preset only selects
   the set; k=5 is the live `control_n` default.
