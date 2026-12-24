# RESULTS — Pattern Maker H2H (#139)

**The 2,400-game matrix is not in this PR.** This file is the slot for the
later integration report (P1 W-D-L, endings, fortress, defense, Soft Must Add,
fork coverage, playtest shortlist). Do not treat empty cells as evidence.

## What this runner PR did run

See the PR body. Expected smoke on the `#133` pin:

```
run_pattern_maker.sh smoke
# cells: pairs, pairs_two with H2H_GAMES=2 (4 games each)
# then validate + summary + compare + pattern + forks
```

Stage 1 `h2h_simplified/` JSONL is a backward-compat fixture only. It is not
Pattern Maker H2H.

## Fill in on the integrated pin

| cell | n | P1 W-D-L | ≤12 | ≤20 | pattern | simul | notes |
|---|---|---|---|---|---|---|---|
| pairs | | | | | | | |
| pairs_two | | | | | | | |
| pairs_add | | | | | | | needs #138 |
| pairs_add_two | | | | | | | needs #138 |
| hold | | | | | | | needs #137 |
| double | | | | | | | needs #137 |
| book | | | | | | | needs #134 |
| challenger | | | | | | | needs #134; split 300–374 vs 10300–10374 |

Incomplete cells must be named explicitly. No custom tactics or per-cell
tuning. Challenger triple frozen as `bridge,constellation,wheel` (PR #143).
