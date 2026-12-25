# Puzzle checks after Developed C

All seven deals use the same directed arc scores, defense threshold, Crescent and Two Zag Zs rules as competitive play. A plain color mismatch is neutral. Lily Delta’s guardians now use blue and pink zags, and the Peacock Court patrol has an orange zag. Their plain rings still allow compatible tiles through. A guardian stays in place and a patrol moves after each successful nonwinning action. Captured player tiles go back to their owner. Solo play keeps exact travel, its own goals and no friendly support requirement.

| Deal | Minimum actions | Compatible finishes | Finishes at distance bound | Difficulty |
|---|---:|---:|---:|---|
| Crown Ascent 1 | 32 | 16 | 1 | Expert |
| Crown Ascent 2 | 34 | 16 | 4 | Expert |
| Crown Ascent 3 | 38 | 8 | 2 | Expert |
| Lily Delta | 16 | 1 | 1 at 14, unreachable | Tricky |
| Peacock Court | 18 | 1 | 1 | Hard |
| Moon Bridge | 13 | 10 | 2 | Tricky |
| Firefly Ring | 14 | 96 | 12 | Hard |

Finishes count distinct assignments of actual tiles to goal sites, ignoring reachability. The loop enumerator visits each placement twelve times, once per start and direction. Divide both loop counts by twelve. These counts describe the space of candidate layouts, not the number of winning move sequences.

Each tile earns one point for entering play plus the distance from the nearest spawn divided by its stride, rounded up. Counted traversal makes every move worth at most one more point. Adjacent swaps can raise only one of the two distances, and captures decrease the total. All valid final layouts therefore give lower bounds. For Lily Delta, a second exhaustive check allows free restarts for the cost of an ADD, ignores blocking by other player pieces and permits repeated adjacent swaps. Even with these advantages no win is possible through action 15. The legal replays attain the listed minima.

Difficulty is a design estimate. A route of 30 or more actions with eight assigned leaves is Expert. A moving patrol or a six-tile enclosing loop with one compatible order up to symmetry is Hard. The shorter fixed-channel and five-tile bridge challenges are Tricky. These labels have no human completion-rate data behind them.

Run the proofs and the matching legal replays with

```sh
cargo test --locked -p apa-kan-core --lib puzzle:: -- --nocapture
cargo test --locked -p apa-kan --no-default-features --lib puzzle_art::
```

## Tactics

Choose **Tactics** from the mode tutorial chooser or Help. The five steps cover the last draft pick, the shared graveyard, a two-color braid, a bead tie and a Two Zag Zs trade. The exercise uses disposable positions and stores progress separately. Run the compiled web test with the existing smoke driver and `SMOKE_TUTORIAL=tactics SMOKE_TUTORIAL_ONLY=1`.
