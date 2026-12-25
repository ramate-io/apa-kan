# Recorded decisions

Each ID specifies pair, seats, pool, profile and enabled mechanics. Action numbers start at one. Node and bench indices start at zero. These examples illustrate the observations in the [report](README.md). They carry no additional statistical weight. Use [trace.py](trace.py) from this directory. It returns the outcome, played action, legal-option counts, witnesses, actual removals and conversions, resolved board with stable IDs and queue. Pass a release runner to include the full ordered legal list.

```sh
python3 -B trace.py archive/score 33-AB-27-natural-C 43
python3 -B trace.py archive/score 23-AB-27-natural-C 75 76
for cell in C Flip; do
  python3 -B trace.py archive/score "09-BA-27-natural-$cell" 5 --legal-binary "$runner"
done
```

## Choosing what happens to the same opponent

All three natural 27 starts with a clean capture and a clean flip on a common target are shown.

| Game and action | Alternatives | Actual resolution |
| --- | --- | --- |
| [33-AB-27-natural-C](archive/score/pair-33.jsonl.gz) · 43 | SWAP 1→0 captures tile 2285974801. SWAP 16→0 flips it. | P1 chose 16→0. The displaced P2 tile at 16 became P1’s without a casualty. P1 won after 56 actions. |
| [10-AB-27-natural-C](archive/score/pair-10.jsonl.gz) · 20 | ADD at 5 from bench slot 0 could remove 3133645727. Slot 4 could convert it. | P2 instead moved 4→23 and converted 2446888480 at 1. A clean flip was chosen. The common target was untouched. |
| [36-AB-27-natural-C](archive/score/pair-36.jsonl.gz) · 31 | SWAP 0→1 could capture 1942265772, MOVE 12→11 could flip it. | P1 moved 0→6 without either effect. P2 won by lockout at 110. |

Two counterexamples to “always flip” follow. In [16-AB-54-natural-C](archive/score/pair-16.jsonl.gz) at 58, P2 chose SWAP 3→0 and removed 4246146145 at 3. SWAP 9→0 would have converted the same tile. P2 won after 85 actions. In [02-AB-27-natural-C](archive/score/pair-02.jsonl.gz) at 64, P2 took a clean capture with SWAP 22→23 despite a clean flip option via MOVE 0→5. Those two options involved different targets.

## What changes on the same board?

**A missing neighbor.** In [07-AB-27-natural-C](archive/score/pair-07.jsonl.gz) at 22, P2 swapped 6→0. The displaced P1 tile 3210632565 at 6 was geometrically surrounded before removal. Pressure removed P2’s 964639043 at neighboring 0 and P1’s 2494175192 at 16. The tile at 6 survived with an open neighbor and stayed P1’s. This was a legal mutual exchange. The intact-board rescore isolates the geometry without assuming that a removals-off game would reach that position.

**A different opening.** In [09-BA-27-natural-C and Flip](archive/score/pair-09.jsonl.gz) the ordered draft and first four moves and effects matched. On action 5 P1 owed an ADD. C admitted eight placements after ten bans. P1 chose slot 0 at 18. With removals off, all 18 placements were legal. P1 chose slot 3 at 18, absent from C’s legal list. P2 won in 75 and 67 actions respectively. Only the shared prefix supports a same-position comparison.

**Braid protection.** In [04-AB-27-natural-C](archive/score/pair-04.jsonl.gz) at 20, P2 placed slot 3 at 5. Tile 3414374195 survived. Zeroing the fulfilled braid channel in the local pressure diagnostic would overwhelm it. This isolates contact protection from redrafting and eligibility changes.

## The reply can change the piece on a winning site

In [23-AB-27-natural-C](archive/score/pair-23.jsonl.gz) P1 claimed Long Crescent on 0, 12, 14, 15, 21. At action 76 P2 tried SWAP 11→12, displacing 2646190347. The incoming P2 tile 1790006527 flipped to P1 at 12. No tile was removed. P1 retained all five exact sites and won. Counting only the announcing board would assign the wrong tile and ownership history to the final formation.

## Early leads and deck advantages can fail

In [11-BA-27-natural-C](archive/score/pair-11.jsonl.gz), P1 flipped 1338902188 at 19 on action 13 and 2256073468 at 18 on action 19. At 20 P1 led by two conversions and four board-plus-bench tiles. On action 28 P2 regained 1338902188 at 7. P2 won by Long Crescent after 53 actions.

In [03-AB-27-asymmetric-C](archive/score/pair-03.jsonl.gz), B held the changed deck as P2. P2 gained a tile at 5 on action 68. The natural account A gained 4236953716 at 24 on action 71. P2’s MOVE 8→21 left the Double Triangle at 2, 4, 22, 23, 24 intact. This is one of the 17 losses by the changed 27-tile side.
