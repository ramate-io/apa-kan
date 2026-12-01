# Capture-e / capture-f routing results (t301u)

Light package: 150 games, minimax vs minimax, seed 300, release,
`--no-default-features`, `--pick search --search-profile exactplay`,
`--budget nodes:33000,iters:650 --no-depth-probe --jobs 4`,
`--pairings minimax:minimax,minimax:minimax --games 75`. Color-permuted
twins use `--mirror-palette permute`. Logs and SUM text are in this
directory. Capture-d baseline is the committed `cc_all` / `cc_all_perm`
cells (identical rules; a 2-game `--ruleset capture-d` smoke on this
branch matched `smoke_cd.jsonl.gz` exactly for seeds 300 and 10300).

**Status (19:43 Europe/London, 1 Dec 2026):** capture-d (reused),
capture-e (both palettes), capture-f1 (both palettes), and capture-f2
permuted are in. capture-f2 on normal decks is still running: **108 of
150** games have finished in `logs/cf2.stdout` (first seating 75/75,
second 33/75). There is no `h2h_cf2_mm.jsonl.gz` yet — the bench writes
the JSONL and SUM only when the whole 150-game cell finishes — so
self-caps, routing, RECOVER and hand sizes are not available for this
partial. Those rows are marked *partial* below and use only stdout
(W-D-L, turns, lockouts, turn-limit, score/elim counts). This file will
be updated when cf2 finishes.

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
| capture-f2 normal | *108/150, in progress* |  |  |  |  |  |  |  |  |  |
| ↳ partial stdout | **45-7-56** | **107.5** | **16 (106.5, 2/5)** | **25 (7)** | **64** | *n/a until jsonl* | *n/a* | *n/a* | *n/a* | *n/a* |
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
| capture-f2 perm | discard 637 | gy 439 | discard (all self 1060) |  |

Elapsed wall from the SUM files (cells often overlapped, so these are
busy-box times, not isolated capacity): e 3857.5s, e-perm 1447.2s,
f1 4537.6s, f1-perm 2258.3s, f2-perm 1552.0s. f2-perm finished at 15:52
Europe/London; f1 on normal decks finished at 13:44.

## Self-capture

Capture-e already cuts self-captures by about 44% on normal decks
(9.47 → 5.33) and 45% on permuted decks (12.14 → 6.67), and sends
**no** tiles to hand. capture-f1 / f2, which discard every self-capture,
do **not** cut that rate any further: f1 is 5.41 / 7.13, f2-perm is
7.07. The leftover events are melee and ADD contact, not a hand-recycle
farm. Opponent-capture rates stay in a tight band (~6.6–7.5) across
every finished cell.

What f does change is the recycle valves. RECOVER drops from ~5–6 per
game under d/e to ~2.2–2.4 under f, because there is no triangle-self →
graveyard path. End-of-game hands shrink further (f1 normal 1.97/2.19,
vs e 3.30/2.97 and d ~6). About 75–79% of removals are discarded; the
rest are the “soft” opponent captures that still go to the shared pile
(triangle under f1, circle under f2).

Games with ≥10 self-captures still exist (f1 13/150, f1-perm 18/150,
f2-perm 23/150) but they no longer restock a hand.

## Qualitative read

**capture-e**, from the previous write-up, still stands. Permuted decks
stay short and mostly score wins; the old “farm your own tiles back into
hand” pattern is gone. Normal decks get longer and stall (28 turn-limit
games, 15 of them draws).

**capture-f1, normal decks.** Close to e on self-caps (5.41) and still
stalls: 31 turn-limit games (13 draws, 18 wins at the cap), score wins
80, lockouts 34 (similar to e and d). Median length is actually a bit
shorter than e (93.5 vs 107.5). Self-captures are a mix of MOVE (439)
and ADD (334), as on e normal. High-self games (seed 10307, 12 self-caps
in 102 plies) discard those tiles and still end in a score win; RECOVER
in that game is only 4. Early lockouts are uncommon (5 before ply 40).
Hands at the end are the smallest of any finished cell (~2 tiles).

**capture-f1, permuted decks.** Still decisive (median 49, 117 score / 29
lockout / 3 TL / 1 repetition). Self-caps 7.13, almost all MOVE (811 of
1,070). Early lockouts (9 < 40, 17 < 60) are in the same band as e-perm,
not a spike. Balance 70-3-77 is a slight P2 lean, similar to capture-d
perm (72-2-76). Highest self-cap game (seed 10367, 14 self / 2 RECOVER,
92 plies) is a P1 score win; the self-caps go to discard in bunches on
MOVE, often alongside an opponent discard (f1’s hard circle path).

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

**capture-f2, normal decks (partial, n=108, stdout only, 19:43 Europe/London).**
First seating is in (75 games): P1 31-7-37, median 119, **21 games
reached 200 plies** (7 draws, 14 wins at the cap), 11 lockouts, 41 score
wins. That is why this cell is slow: more than a quarter of the first
seating is a full turn-limit search. Second seating is 33/75: P1 14-0-19,
median 83, 4 more 200-ply games, 5 lockouts, 23 score wins, no draws
yet. Combined 45-7-56, median 107.5, 16 lockouts, 25 turn-limit games (7
draws), 64 score, 3 eliminations. The stall pattern matches e and f1 on
normal decks. Self-caps and routing have to wait for the JSONL.

## Why cf2 is slow, and why it was left at `--jobs 4`

At 19:37 Europe/London the only `apa-kan-bench` on the box was cf2:
`--jobs 4`, 5 threads (main + 4 workers), about 330–420% CPU. The
machine has 8 cores; `top` showed ~32% idle and ~7 GB free. `sand-host`
was using about one core. `cd_near` had already finished. Cores are not
fully busy, but they are not being stolen by another bench either.

The slowness is the work itself. capture-f2 on normal decks produces
many 200-ply games (21 of the first 75 seatings, 25 of 108 overall).
Each of those is a full exactplay search at 33,000 nodes per ply. A
stretch of those in flight at `--jobs 4` easily looks like “11 games in
two hours.” After the last first-seating stragglers finished, the second
seating started completing faster (median 83 so far).

I did **not** raise `--jobs` or restart the process. The bench keeps
game logs in memory and writes `h2h_cf2_mm.jsonl.gz` / `.txt` only at
the end (the process has no open file descriptor for those paths, and
`write_games_log` runs after all 150 games). Killing it would lose every
completed game. `--jobs` cannot be changed on a running process. The
current PID has been running since 18:52 Europe/London; stdout still
starts at the original 13:44 header and shows each game id at most
twice (two seatings), so I treated it as a single cell and left it
alone.

## ETA for cf2

108/150 at 19:43 Europe/London; 42 games remain, all in the second
seating. If the second seating stays shorter than the first, this
should finish late this evening, about **22:30–00:30 Europe/London**.
If another cluster of 200-ply games shows up, it can run into the early
hours of 2 Dec, about **01:00–03:00**. I will add the f2-normal logs,
update this file, and refresh the PR body when it finishes.

## Interim recommendation

Capture-e still does the job Liam asked about: the hand-recycle free
pass is gone, self-capture rate is about halved, permuted decks stay
decisive, and it has the lowest self-cap rates of the finished cells.
f1 and f2 do not improve on that rate. Their extra cost is more
discarded material and, for f2 on permuted decks, a lockout spike (42)
and a P2 lean (67-1-82). f1 is the better of the two fallbacks on the
similar-color evidence (70-3-77, 29 lockouts, still decisive).

On same-palette decks, e and f1 both stall (28 and 31 turn-limit games).
The cf2 partial (25 turn-limit games already, median 107.5, n=108)
looks like the same stall. I would not make e, f1, or f2 the default
until cf2 normal is in, and even then the stall on normal decks is a
reason to consider a narrower change: send only triangle self-captures
to the shared pile instead of the hand, and leave circle routing as in
capture-d.

## Open questions

- Is capture-e’s extra stalling on normal decks acceptable? f1 does not
  obviously fix it; f2 normal is still running.
- Harder vs softer opponent captures: on permuted decks, f1 (triangle
  softer / circle harder) looks healthier than f2 (the inverse).
- CLAIM / Pass / RECOVER still count as triangle, same as capture-d.
- Shared-graveyard exit, and which mark routes a removal, remain open
  from #113.
- Early lockouts under f2 perm are frequent enough to revisit the
  valves suggested on #113 (frozen + no strict-legal ADD + empty pile).
