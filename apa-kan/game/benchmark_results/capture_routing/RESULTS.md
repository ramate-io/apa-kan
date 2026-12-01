# Capture-e / capture-f routing results (t301u)

Light package: 150 games, minimax vs minimax, seed 300, release,
`--no-default-features`, `--pick search --search-profile exactplay`,
`--budget nodes:33000,iters:650 --no-depth-probe --jobs 4`,
`--pairings minimax:minimax,minimax:minimax --games 75`. Color-permuted
twins use `--mirror-palette permute`. Logs and SUM text are in this
directory. Capture-d baseline is the committed `cc_all` / `cc_all_perm`
cells (identical rules; a 2-game `--ruleset capture-d` smoke on this
branch matched `smoke_cd.jsonl.gz` exactly for seeds 300 and 10300).

**Status:** capture-d (reused) and capture-e (both palettes) are in.
capture-f1 and capture-f2, each with a perm twin, are still running
(`run_cells.sh` / `run_all_waves.sh`; outputs `h2h_cf1_mm`,
`h2h_cf1_perm_mm`, `h2h_cf2_mm`, `h2h_cf2_perm_mm`). This file will be
updated when they finish.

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

## Results so far

| cell | P1 W-D-L | turns med | lockouts (med, &lt;40/&lt;60) | TL (draws) | score wins | self-caps/g | opp-caps/g | RECOVER/g | end hands P1/P2 | dest |
|---|---|---|---|---|---|---|---|---|---|---|
| capture-d (`cc_all`) | 73-7-70 | 91.0 | 33 (107, 5/6) | 11 (7) | 104 | 9.47 | 6.96 | 5.51 | 5.99/5.89 | hand 60.3%, gy 39.7% |
| capture-e | 66-15-69 | 107.5 | 34 (109, 4/6) | 28 (28) | 82 | **5.33** | 6.75 | 5.07 | 3.30/2.97 | discard 50.9%, gy 49.1%, hand 0 |
| capture-d perm | 72-2-76 | 60.0 | 16 (51, 7/9) | 3 (2) | 131 | 12.14 | 7.53 | 6.30 | 7.41/7.80 | hand 60.3%, gy 39.7% |
| capture-e perm | 77-4-69 | 54.0 | 26 (48, 10/19) | 3 (3) | 120 | **6.67** | 7.33 | 5.58 | 4.50/4.23 | discard 50.9%, gy 49.1%, hand 0 |

capture-e routing breakdown (inferred from dest + self/opp):

| cell | tri opp→discard | tri self→gy | circle opp→gy | circle self→discard |
|---|---|---|---|---|
| capture-e | 555 | 432 | 457 | 367 |
| capture-e perm | 626 | 558 | 474 | 442 |

## Self-capture

Capture-e cuts self-captures by about 44% on normal decks (9.47 → 5.33)
and 45% on permuted decks (12.14 → 6.67). That is the main effect Liam
was after: on color-similar decks, bots no longer get a free triangle
self-capture back into hand. End-of-game hands shrink by ~2.5–3 tiles.
Opponent-capture rates stay almost the same, so the rule is not
suppressing real fights.

On normal decks the leftover self-captures are often ADDs (359 of 799)
as well as MOVEs (384). On permuted decks MOVE dominates (704 of 1,000);
contact is more lethal, so self-captures happen in the melee rather than
as a recycling ADD. Games with ≥10 self-captures drop in rate but don't
disappear (13 of 150 normal, 24 of 150 perm). Those leftover events now
go to the shared pile (triangle) or leave the game (circle); they do not
restock the mover's hand.

## Qualitative read (capture-e)

**Permuted decks (the complaint).** Games stay short and mostly score
wins (median 54 plies, 120 score / 26 lockout / 4 draws). Early lockouts
are more common than under capture-d (10 before ply 40, 19 before 60).
Several of those are P2 wins in under 30 plies with a still-large P1
hand — a frozen side with no legal ADD or RECOVER, the same "strict ADD
+ empty pile" lockout already noted on #113, now a bit more frequent
because discarded tiles cannot come back. High self-capture games (e.g.
seed 10323, 14 self-caps, 13 RECOVERs) still cycle material through the
shared pile, but that costs a turn each time and no longer grows the
hand. Counterplay is mostly MOVE captures of the opponent (801, vs 704
self). I did not see the old "almost like they don't want to play"
pattern of farming one's own tiles back into hand.

**Normal decks.** Balance is still close (66-15-69) but games get
longer (median 107.5 from 91) and much more often stall: 28 turn-limit
draws vs 11, and score wins fall 104 → 82. Lockout count is almost
unchanged (34 vs 33). Closing the hand-recycle pass seems to remove a
way to break same-palette standoffs, so some games just dry up. That is
the main worry with capture-e so far, and it is why the capture-f cells
(every self-capture discarded, no self-to-graveyard recycle either) are
worth finishing.

Ping-pong re-flips were already near zero under capture-d's 2-ply
no-return (10 in `cc_all`, 0 in the perm twin). I have not replayed
flips for the e cells yet; the 2-ply window is unchanged.

## Interim recommendation

Capture-e does the job on similar-color decks: self-capture farming
into hand is gone, self-capture rate is about halved, and games stay
decisive. On same-palette decks it also cuts self-caps, but it adds
turn-limit draws. I would not make it the default until the capture-f
cells are in — those test Liam's fallback (all self-captures discarded;
triangle vs circle as harder/softer opponent captures). If f also
stalls on normal decks, a smaller change than full discard (send
triangle self-captures to the shared pile *only*, leave circle routing
as in capture-d) might be enough to kill the free pass.

## Open questions

- **Is capture-e's extra stalling on normal decks acceptable?** If not,
  f1/f2, or a narrower "triangle self-capture → shared pile only" rule,
  may be better.
- **Harder vs softer opponent captures.** Discard is treated as harder
  (gone for good) and graveyard as softer (either player may RECOVER).
  f1: triangle softer, circle harder. f2: the inverse. Liam did not
  pick an assignment; both are running.
- **CLAIM / Pass / RECOVER still count as triangle**, same as capture-d.
  Under capture-e that means a CLAIM discards the opponent tile and
  still scores.
- **Shared-graveyard exit, and which mark routes a removal**, remain
  open from #113.
- **Early lockouts** (frozen + no strict-legal ADD + empty or drained
  pile) are a bit more common under capture-e perm. The valves suggested
  on #113 still apply.
