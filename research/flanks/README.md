# Flanks versus Short Arc

Research only. Do not merge. Based on the J7 client candidate at `9730f467` in #283.
No selectable book, save format, hosted game or deployment changes.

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
extract the supplied recordings into `out` and skip the second command.
The binary and derived replay frames are disposable. Use a fresh output directory
after changing the deck generator, rules, search policy or budget.
