# Puzzle checks after Developed C

All seven deals use the same movement, swap, directed arc scores, defense threshold, Crescent and Two Zag Zs rules as competitive play. Each extra ring needs a distinct friendly neighbor that matches or ties at the origin. A move or swap blocks each displaced tile from returning to its origin for two more player actions.

Puzzle opponents cannot be swapped. A guardian stays in place. After each successful nonwinning action a patrol moves if it can. This response is part of the same action. Captured player tiles return to their owner. Lily Delta’s guardians have blue and pink zigzags. The Peacock Court patrol has an orange zigzag. Their plain rings allow compatible tiles through.

| Deal | Minimum actions | Compatible finishes | Finishes at distance bound | Difficulty |
|---|---:|---:|---:|---|
| Crown Ascent 1 | 32 | 16 | 16 | Expert |
| Crown Ascent 2 | 36 | 8 | 2 | Expert |
| Crown Ascent 3 | 39 | 4 | 4 | Expert |
| Lily Delta | 16 | 1 | 1 | Tricky |
| Peacock Court | 18 | 1 | 1 | Hard |
| Moon Bridge | 12 | 10 | 10 | Tricky |
| Firefly Ring | 13 | 96 | 32 | Hard |

Finishes count distinct assignments of tiles to goal sites, ignoring reachability. Different move sequences can reach the same layout. The loop enumerator visits each placement twelve times, once per start and direction. The table divides both raw loop counts by twelve.

Each tile earns one point for entering play plus the distance from the nearest spawn divided by its stride, rounded up. Counted traversal makes every move worth at most one more point. Adjacent swaps can raise only one of the two distances, and captures decrease the total. The smallest sum across compatible layouts gives a lower bound on the number of actions.

All seven deals have legal replays that attain the bound. The Crown Ascent solver interleaves the eight climbs to bring helpers into position. Each of the other boards has a replay in `puzzle_art`. The engine checks support, traversal, captures, the return window and puzzle-specific win conditions on those routes.

Difficulty is a design estimate. A route of 30 or more actions with eight assigned leaves is Expert. A moving patrol or a six-tile enclosing loop is Hard. The shorter fixed-channel and five-tile bridge challenges are Tricky. These labels have no human completion-rate data behind them.

Run the proofs and the matching legal replays with

```sh
cargo test --locked -p apa-kan-core --lib puzzle:: -- --nocapture
cargo test --locked -p apa-kan --no-default-features --lib puzzle_art::
```

## Tactics

Choose **Tactics** from the mode tutorial chooser or Help. The five steps cover the last draft pick, the shared graveyard, a two-color braid, a bead tie and a Two Zag Zs trade. The exercise uses disposable positions and stores progress separately. Run the compiled web test with the existing smoke driver and `SMOKE_TUTORIAL=tactics SMOKE_TUTORIAL_ONLY=1`.
