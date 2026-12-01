# Capture-e / capture-f routing results (t301u, t305u)

Light package: 150 games, minimax vs minimax, seed 300, release,
`--no-default-features`, `--pick search --search-profile exactplay`,
`--budget nodes:33000,iters:650 --no-depth-probe --jobs 4`,
`--pairings minimax:minimax,minimax:minimax --games 75`. Color-permuted
twins use `--mirror-palette permute`. Logs and SUM text are in this
directory. Capture-d baseline is the committed `cc_all` / `cc_all_perm`
cells (identical rules; a 2-game `--ruleset capture-d` smoke on this
branch matched `smoke_cd.jsonl.gz` exactly for seeds 300 and 10300).

**Status:** all eight cells are in. capture-f2 on normal decks finished
at 21:59 Europe/London, 1 Dec 2026 (`h2h_cf2_mm`, elapsed 3915.7s).

## Capture-d "everything goes to hand" is the rule, not a bug

Under `--mark-capture-routing shared` the acting tile's mark routes each
removal (CLAIM, Pass and RECOVER count as triangle):

| acting tile | opponent tile | own tile |
|---|---|---|
| triangle | shared graveyard | **hand** |
| dot (circle) | **hand** | shared graveyard |

In `h2h_cc_all_mm` (150 games) 1,486 of 2,465 removals (60.3%) go to
hand and 979 (39.7%) to the shared graveyard. The largest single flow is
triangle self-capture → hand (1,014, 41%). On the permuted twin it is
1,314 of 2,951 (45%), and self-captures rise from 9.47 to 12.14 per
game. The shared pile stays small because RECOVER drains it (~5.5–6.3
per game; end-of-game pile size ~1.4–1.7), so a human watching hands
grow can easily think every capture goes to hand. This is the free pass
already flagged on #113.

**Scoring is independent of destination.** Each opponent tile removed
still scores 1, including discarded tiles under capture-e / f. Self-captures
never score.

## Results

`TL (draws)` is turn-limit games, with the number of those that are
draws in parentheses. Some turn-limit games still name a winner (score
or control at the cap). An earlier draft of this file counted every
capture-e turn-limit game as a draw; the W-D-L column was already
correct (15 draws, not 28).

| cell | P1 W-D-L | turns med | lockouts (med, <40/<60) | TL (draws) | score wins | self-caps/g | opp-caps/g | RECOVER/g | end hands P1/P2 | dest |
|---|---|---|---|---|---|---|---|---|---|---|
| capture-d (`cc_all`) | 73-7-70 | 91.0 | 33 (107, 5/6) | 11 (7) | 104 | 9.47 | 6.96 | 5.51 | 5.99/5.89 | hand 60.3%, gy 39.7% |
| capture-e | 66-15-69 | 107.5 | 34 (109, 4/6) | 28 (15) | 82 | **5.33** | 6.75 | 5.07 | 3.30/2.97 | discard 50.9%, gy 49.1%, hand 0 |
| capture-f1 | 65-13-72 | 93.5 | 34 (95, 5/9) | 31 (13) | 80 | 5.41 | 6.59 | 2.43 | 1.97/2.19 | discard 75.6%, gy 24.4%, hand 0 |
| capture-f2 | 68-10-72 | 107.0 | 31 (96, 3/10) | 32 (10) | 81 | 5.38 | 6.58 | 2.15 | 2.16/2.01 | discard 78.2%, gy 21.8%, hand 0 |
| capture-d perm | 72-2-76 | 60.0 | 16 (51, 7/9) | 3 (2) | 131 | 12.14 | 7.53 | 6.30 | 7.41/7.80 | hand 60.3%, gy 39.7% |
| capture-e perm | 77-4-69 | 54.0 | 26 (48, 10/19) | 3 (3) | 120 | **6.67** | 7.33 | 5.58 | 4.50/4.23 | discard 50.9%, gy 49.1%, hand 0 |
| capture-f1 perm | 70-3-77 | 49.0 | 29 (52, 9/17) | 3 (2) | 117 | 7.13 | 7.30 | 2.44 | 3.08/2.85 | discard 78.2%, gy 21.8%, hand 0 |
| capture-f2 perm | 67-1-82 | 48.5 | **42 (48, 13/32)** | 2 (1) | 105 | 7.07 | 7.17 | 2.22 | 2.90/2.76 | discard 79.4%, gy 20.6%, hand 0 |

Routing breakdown (inferred from dest + self/opp; f self-captures are
all discarded, so the acting mark is not recoverable from dest alone):

| cell | tri opp | circ opp | tri self | circ self |
|---|---|---|---|---|
| capture-d | gy 572 | hand 472 | hand 1014 | gy 407 |
| capture-d perm | gy 665 | hand 465 | hand 1314 | gy 507 |
| capture-e | discard 555 | gy 457 | gy 432 | discard 367 |
| capture-e perm | discard 626 | gy 474 | gy 558 | discard 442 |
| capture-f1 | gy 439 | discard 550 | discard (all self 812) |  |
| capture-f1 perm | gy 473 | discard 622 | discard (all self 1070) |  |
| capture-f2 | discard 596 | gy 391 | discard (all self 807) |  |
| capture-f2 perm | discard 637 | gy 439 | discard (all self 1060) |  |

Elapsed wall from the SUM files (cells often overlapped, so these are
busy-box times, not isolated capacity): e 3857.5s, e-perm 1447.2s,
f1 4537.6s, f1-perm 2258.3s, f2 3915.7s, f2-perm 1552.0s. f2-perm
finished at 15:52 Europe/London; f2 on normal decks finished at 21:59.
The normal f2 cell was slow because many games reached the 200-ply cap
(especially in the first seating). It was left at `--jobs 4`: the bench
writes the JSONL only at the end, so a restart would have lost every
completed game.

## Self-capture rates

Capture-e already cuts self-captures by about 44% on normal decks
(9.47 → 5.33) and 45% on permuted decks (12.14 → 6.67), and sends
**no** tiles to hand. capture-f1 / f2, which discard every self-capture,
do **not** cut that rate any further: f1 is 5.41 / 7.13, f2 is 5.38 /
7.07. The leftover events are melee and ADD contact, not a hand-recycle
farm. Opponent-capture rates stay in a tight band (~6.6–7.5) across
every cell.

What f does change is the recycle valves. RECOVER drops from ~5–6 per
game under d/e to ~2.2–2.4 under f, because there is no triangle-self →
graveyard path. End-of-game hands shrink further (f1 normal 1.97/2.19,
f2 2.16/2.01, vs e 3.30/2.97 and d ~6). About 75–79% of removals are
discarded; the rest are the “soft” opponent captures that still go to
the shared pile (triangle under f1, circle under f2).

Games with ≥10 self-captures still exist (f1 13/150, f1-perm 18/150,
f2 16/150, f2-perm 23/150) but they no longer restock a hand.

## Why minimax plays self-captures (t305u)

The question is why the bots still evaluate self-captures as good
moves, especially under f1 where an own tile is discarded. Every
self-capturing action in the capture-d, capture-e, and f1 logs (normal
and permuted) was replayed, and every legal alternative in that
position was applied. The replay tool is
`apa-kan/core/examples/selfcap_diag.rs`.

Classification:

- **forced:** no legal non-Pass action avoids a self-capture.
- **collateral:** the chosen move also captured at least one opponent
  tile, and a clean alternative existed.
- **preferred:** the chosen move was a *pure* self-capture (no opponent
  tile) and at least one legal non-Pass move existed that killed no own
  tile.

“Leaf” is `evaluate_with(..., SearchConfig::exactplay())` after the
move, from the mover’s point of view.

| cell | self-cap actions | forced | collateral | preferred | preferred: leaf likes / dislikes | preferred leaf Δ (mean / med) |
|---|---|---|---|---|---|---|
| capture-d | 1211 | 22 (1.8%) | 783 (64.7%) | 406 (33.5%) | 85 / 321 | −85 / −67 |
| capture-d perm | 1565 | 22 (1.4%) | 994 (63.5%) | 549 (35.1%) | 117 / 432 | −86 / −68 |
| capture-e | 677 | 19 (2.8%) | 547 (80.8%) | 111 (16.4%) | 5 / 106 | −294 / −262 |
| capture-e perm | 876 | 18 (2.1%) | 712 (81.3%) | 146 (16.7%) | 9 / 137 | −230 / −209 |
| capture-f1 | 707 | 18 (2.5%) | 595 (84.2%) | 94 (13.3%) | 2 / 92 | −265 / −237 |
| capture-f1 perm | 958 | 19 (2.0%) | 792 (82.7%) | 147 (15.3%) | 6 / 141 | −223 / −217 |

Forced is rare everywhere (~2%). The majority are collateral, and that
share rises under e and f1 (about 65% on capture-d, 81–84% on e/f1).
Closing the hand-recycle path mostly removes **preferred** self-captures
(33–35% on d, 16–17% on e, 13–15% on f1). Of preferred events on
capture-d, **370 / 406** (and 498 / 549 perm) go to **hand**. On f1 they
all go to discard.

Logged `tokens` never increase on these self-captures. Mark routing
overwrites `CaptureDest::Tokens` before `earn_budget` (`game.rs`, the
`CaptureDest::Tokens` branch in apply), so a self-capture under d/e/f
does not farm a spawn token.

The leaf usually does *not* think a pure self-capture is good.
`evaluate_with` in `apa-kan/core/src/ai/eval.rs`:

- A tile on the board is worth `48 + 24*weight + 6*dots + 10*emblem` in
  material, plus `32` presence, plus geometry / margin / contact /
  at-risk — typically ~90–130 for a light tile.
- The same tile on the bench is only `28 + 10*weight + 8*emblem`.
- `budget = 90 * (budget(me) − budget(opp))`, and `Game::budget` is
  `min(tokens, bench.len())`. A self-capture **to hand** can raise
  usable budget when the bench was the bottleneck, which is a real +90
  and is the one leaf term that can make a triangle self-capture to
  hand look close to break-even. Even then, 79% of preferred capture-d
  self-caps still have a *worse* leaf than a clean alternative (mean Δ
  about −85).
- The shared graveyard is invisible in the leaf (no graveyard terms in
  `eval.rs`). Discard and self-to-gy therefore look the same: pure
  material loss. That is why preferred e/f1 deltas are around −230 to
  −294, and why the leaf “likes” only 2 of 94 preferred f1 events.
- `SearchConfig::exactplay()` leaves `eval_capture_score` at **0**, so
  getting closer to the capture-score target is invisible until a
  terminal score win.
- Move ordering and quiescence already distinguish own from enemy:
  `capture_hint` only looks at adjacent enemies, and quiescence `gain`
  counts only opponent removals (`minimax.rs`).
- `SelfCapturePenalty` exists as a rule and is **Off** on these presets.

Two worked examples:

1. **Capture-d hand recycle.** Seed 300, ply 2 (turn 3), P1 ADDs onto
   node 6 and pops the tile just placed on node 5 back to hand. P1 later
   re-ADDs it onto 5 (ply 4) and does the same again at ply 6 (ADD onto
   8 pops node 6 back to hand). 26 clean alternatives existed; the leaf
   was 37 points worse than a clean ADD to the same node with a
   different bench tile. A 4,000-node search already prefers the recycle
   (17 vs −11). This is the pattern that looks like “they don’t want to
   play.” f1 deletes the trick: preferred ADDs fall from 134 on d to 14
   on f1.

2. **f1 look-ahead sacrifice, not a leaf preference.** Seed 300, ply 14
   (turn 15), P1 MOVE 7→0 discards an own tile on node 1. 27 clean moves
   existed; best was MOVE 8→4, leaf +20 vs −255 for the sacrifice
   (Δ −275). A 4,000-node search rates the sacrifice *less bad* (−134 vs
   −228). The same seed and ply under capture-e looks the same, with the
   tile going to the shared graveyard instead of discard. So when f1
   still self-captures with a clean alternative on the board, it is
   usually search treating the clean move as a trap, not “self-captures
   score well.” (4,000-node scores are shallower than the logged 33,000
   and sometimes slam into the `WIN = 50_000` terminal; they are only a
   sign of the direction.)

f1 does not cut collateral self-captures — those stay, and are the
bulk. It sharply cuts preferred ones, and almost none of the leftovers
are ones the leaf evaluates as good.

Non-tactical options, not playstyle hacks:

- **Rules:** stop sending triangle self-captures to hand (the narrower
  change: only that flow goes to the shared pile, leave circle routing
  as in capture-d). That is exactly the 370/406 preferred hand-recycles
  on capture-d. Or turn on `SelfCapturePenalty` so a self-capture awards
  a capture point to the opponent.
- **Eval, tuned from results:** give `eval_capture_score` a non-zero
  value under capture-score (it is 0 today in exactplay), and add a
  leaf term for tiles in the shared graveyard / discarded material so e
  and f1 are not identical at the leaf. Do not add a “don’t self-capture”
  term in move generation.

## Qualitative read

**capture-e.** Permuted decks stay short and mostly score wins; the old
“farm your own tiles back into hand” pattern is gone. Normal decks get
longer and stall (28 turn-limit games, 15 of them draws).

**capture-f1, normal decks.** Close to e on self-caps (5.41) and still
stalls: 31 turn-limit games (13 draws, 18 wins at the cap), score wins
80, lockouts 34 (similar to e and d). Median length is a bit shorter
than e (93.5 vs 107.5). Self-captures are a mix of MOVE (439) and ADD
(334). High-self games (seed 10307, 12 self-caps in 102 plies) discard
those tiles and still end in a score win; RECOVER in that game is only
4. Early lockouts are uncommon (5 before ply 40). Hands at the end are
the smallest of any cell (~2 tiles).

**capture-f1, permuted decks.** Still decisive (median 49, 117 score / 29
lockout / 3 TL / 1 repetition). Self-caps 7.13, almost all MOVE (811 of
1,070). Early lockouts (9 < 40, 17 < 60) are in the same band as e-perm,
not a spike. Balance 70-3-77 is a slight P2 lean, similar to capture-d
perm (72-2-76). Highest self-cap game (seed 10367, 14 self / 2 RECOVER,
92 plies) is a P1 score win; the self-caps go to discard in bunches on
MOVE, often alongside an opponent discard (f1’s hard circle path).

**capture-f2, normal decks.** Now complete, and it matches the stall on
e and f1: P1 68-10-72, median 107, 32 turn-limit games (10 draws), 31
lockouts (only 3 before ply 40), 81 score wins, 6 eliminations.
Self-caps 5.38, almost the same as e and f1, a mix of MOVE (424) and
ADD (341). RECOVER 2.15, end hands ~2, dest 78.2% discard / 21.8%
graveyard. Highest self-cap game (seed 10307, 14 self-caps, 119 plies)
is a P2 score win. This cell was slow because many first-seating games
ran to 200 plies.

**capture-f2, permuted decks.** This is the one that looks worse. Median
48.5 and only 2 turn-limit games, but lockouts jump to 42 (med 48; 13
before ply 40, 32 before 60) and P2 wins more often (67-1-82). Score
wins fall to 105. Self-caps 7.07, again MOVE-heavy (802). Several early
P2 lockouts happen with almost no material deficit (seed 369, ply 14,
one self-cap; seed 363, ply 24). Triangle opponent captures are the
hard path here (discard 637), so a triangle fight takes tiles out of
the game for good; the shared pile only gets circle opponent captures
(439) and is used less (RECOVER 2.22). I would not pick f2 over f1 on
the similar-color evidence.

## Recommendation

Capture-e still does the job Liam asked about: the hand-recycle free
pass is gone, self-capture rate is about halved, permuted decks stay
decisive, and it has the lowest self-cap rates of the eight cells. f1
and f2 do not improve on that rate. Their extra cost is more discarded
material and, for f2 on permuted decks, a lockout spike (42) and a P2
lean (67-1-82). f1 is the better of the two fallbacks on the
similar-color evidence (70-3-77, 29 lockouts, still decisive).

On same-palette decks, e, f1, and f2 all stall (28, 31, and 32
turn-limit games). I would not make any of them the default. A narrower
change may be enough to kill the free pass: send only triangle
self-captures to the shared pile instead of the hand, and leave circle
routing as in capture-d. That is also the change that directly targets
the preferred hand-recycles in the diagnosis above. If a fallback is
wanted, pick f1 rather than f2.

## Open questions

- Is capture-e’s extra stalling on normal decks acceptable? f1 and f2
  do not fix it.
- Harder vs softer opponent captures: on permuted decks, f1 (triangle
  softer / circle harder) looks healthier than f2.
- Should the narrower “triangle self-capture → shared pile only” rule
  be benchmarked next?
- CLAIM / Pass / RECOVER still count as triangle, same as capture-d.
- Shared-graveyard exit, and which mark routes a removal, remain open
  from #113.
- Early lockouts under f2 perm are frequent enough to revisit the
  valves suggested on #113 (frozen + no strict-legal ADD + empty pile).
- `eval_capture_score` is 0 in exactplay, and the shared graveyard is
  invisible in the leaf. Worth a results-tuned eval pass, separate from
  any routing change.
