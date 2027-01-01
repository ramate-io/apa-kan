# Flanks versus Short Arc

Research only. Do not merge. Based on the J7 client candidate at `9730f467` in #283.
No selectable book, save format, hosted game or deployment changes.

## Recommendation

Keep Short Arc in Book A. The five-site outline looks simple, but this study found
few ways to make it. On the same 40 seat assignments, Short Arc could be completed
in 17 games and won six. Flanks could be completed in two and won one. The largest
difference came before the decision to finish. The bots were one site short on
210 of 2,039 decisions with Short Arc and only 13 of 1,969 with Flanks. A legal
finish was available 1.52 versus 0.10 times per 100 actions, a paired change of
−1.42 [−2.25, −0.73]. Two Flanks offers give very little information about preference.

Seed was part of 21 wins in Book A and 26 in the alternative, including one shared
with Diamond. The study is too small to establish a shift toward Seed, a capture
increase, a lockout difference or a reliable change in game length. See
[all paired intervals and family counts](results.md). The minimax bots took an
unbreakable claim on all 67 decisions where one was available. Their ability to
set up long routes, the behavior of specialist decks and human recognition remain
open questions.

A follow-up could keep the same boundary line and require four consecutive perimeter
sites instead. On either side three adjacent home sites are excluded, leaving a run
of 13 sites and ten possible four-site windows. This version has not been scored.
For the existing book, a printed-circle highlight on inspection could help people
follow a Short Arc without changing its rules.

### Three recorded positions

- **An unexpected flank.** In `87021106-0-flanks`, before action 41, Player 1 held
  2, 22 and 23 on the right. Moving 1 → 4 surrounded and flipped 24, completing five
  sites from three. None of seven replies could break it. Player 2 added at 6.
  This example also shows why recognizing a completed shape and anticipating a
  winning move can differ.
- **A breakable flank.** In `87021102-0-flanks` at action 62, Player 2 could
  move 13 → 4 to claim that same side. One of 12 replies would break it. The bot
  instead moved 2 → 12 and later won with Seed. This was the only other offer.
- **A Short Arc on the other side.** In `87021102-1-arc` at action 27, a swap
  from 15 to 13 armed 10, 13, 14, 16. Player 2 added at 6. The arc survived.
  This is placement 3 of 14 on the Short Arc comparison card.

## Question and design

Can five consecutive sites on the perimeter replace Short Arc as a distinct winning route?
A Flank uses the two shoulders **between** three adjacent outer tips. For example,
the left edge runs 10 → 11 → 13 → 14 → 15. Crown on the same side uses
10, 13, 15 and the inner site 12. The old Double Triangle generator already describes
the requested five sites exactly. No extra central tile or petal is required.

The release build of the study uses the current core in a disposable directory.
It substitutes Double Triangle for Arc in the Book A family list only in the treatment
process. Both arms use J7, the same 22 cost and 22 movement limits and the same
Crown, Diamond and Seed. Standard home exclusions leave 14 Short Arcs or 5 Flanks,
reducing the total from 30 to 21 placements per side. This tests the whole replacement.
Piece count, location and number of placements change together.

- Twenty independent pairs of starter seeds (87021100 through 87021139 in order).
  Pick once per pair with the stock heuristic, validate all eleven tiles and swap
  those exact hands for the reverse game. The lower seed drives play in all four games.
  These are ordinary generated hands. The experiment does not cover curated counters.
- Both seat orders with both books give 80 scored games. Two unscored pilots used
  760000 and 760001. Four workers maximum, one process per game. No replacements.
- Exactplay minimax on both sides. 33,000 nodes, 650 iterations, no depth probe.
  Both evaluation and search consult the active book. No tuning for five-tile threats.
- Count legal completion offers and chosen Holds once per decision per family.
  A geometric near miss can be blocked or unreachable. Simulate each legal finish
  and every legal reply to identify unbreakable placements. A reply must dislodge
  at least one site from that exact claim. Other claims are evaluated separately.
- Replay uses legal indices from the opening seed. Compare both hands, legal action
  counts, actions, post-action hashes, removals of opposing tiles, gains from flips,
  threats, legal finishes, armed masks and terminal result. Search is skipped on replay.

## Reproduce

From this directory with the repository toolchain and Python 3.11 or newer on Linux.

```sh
python3 build.py
WORKERS=4 python3 run.py
python3 run.py --replay
python3 report.py > results.md
python3 compare.py
```

The runner resumes validated recordings in `out`. For replay without scoring,
replace the second command with `python3 -m zipfile -e games.zip out`.
The summary is in [results.md](results.md) and [games.csv](games.csv).
Open the generated `out/Flanks.html` locally to compare the geometry and inspect
a recorded winning move. The first card shows the left-edge example. The second
card turns with it. Legal reply counts are in `out/opportunities.json`.
The binary and derived replay frames are disposable. Use a fresh output directory
after changing the deck generator, rules, search policy or budget.
