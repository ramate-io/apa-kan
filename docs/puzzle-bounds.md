# Puzzle checks after Developed C

All 35 deals use the same movement, swap, directed arc scores, defense threshold, Crescent and Carving rules as competitive play. Each extra ring needs a distinct friendly neighbor that matches or ties at the origin. A move or swap blocks each displaced tile from returning to its origin for two more player actions.

Puzzle opponents cannot be swapped. A guardian stays in place. After each successful nonwinning action a patrol moves if it can. This response is part of the same action. Captured player tiles return to their owner. Heron Ford’s guardian admits blue through its plain ring and blocks orange with its zigzag. Lily Delta’s guardians have blue and pink zigzags. The Peacock Court patrol has an orange zigzag. Their plain rings allow compatible tiles through.

## First Steps

The twelve puzzles use their own score keys. The original five are now **Warm-ups**. Selecting an older saved First Steps board continues in Warm-ups. Both playlists accept over-par wins.

The [course tests](../apa-kan/core/src/puzzle/verify/course.rs) replay one winning route per board. The bounded search checks for shorter wins and counts the shortest sequences, including branches where a removal can be claimed.

| Key | Lesson | Par | Shortest |
|---|---|---:|---:|
| `petal` | Choose a start exactly two steps from the flower. | 2 | 1 |
| `roads` | Cross a guardian with a shared plain color. | 4 | 2 |
| `helping` | Place a neighbor beside the double before it departs. | 4 | 1 |
| `company` | Compare neutral support with two unmatched bead contacts. | 6 | 8 |
| `narrows` | Choose a safe bank for each color beside the zags. | 6 | 8 |
| `morning` | Compare plain and beaded blue beside green. | 5 | 4 |
| `moon-pass` | Compare a single zag and a double zag with the same Crescent Moon. | 5 | 1 |
| `trading` | Start the swap with the plain pink single. | 7 | 98 |
| `threads` | Survive three zag hits with a full braid. | 4 | 2 |
| `sisters` | Support the triple with two distinct friendly neighbors. | 6 | 10 |
| `bond` | Bring enough matching strength to withstand two zag hits. | 7 | 5 |
| `night-garden` | Fill four lanterns and defend the left one against matching zags. | 6 | 14 |

The course uses the standard movement and scoring rules. Each comparison can be replayed with Undo.

- In **Two Roads**, either two-dot tile can reach a flower across the guardian with the same plain color. The other guardian blocks passage. The occupied site counts as one step.
- In **Strange Company**, put the orange double on the left and try each blue double in the middle. The plain double survives and supports the orange double through a neutral contact. The beaded double takes one hit from the orange tile and one from the fixed green guardian. Two hits tie its defense and send it back to hand. Removing the guardian leaves one hit, so the tile survives but gives no support.
- In **Morning Dew**, take each blue tile to the landing by the green guardian. The bead returns to hand. The plain tile survives. The bead matches the guardian on the short path.
- In **Trading Places**, bring each pink single beside the same double. Only the plain single can initiate. All 98 shortest action sequences require a swap. They include both sides of the board and different placement orders.
- In **Loose Threads**, fill all three lanterns. Either triple can help the double move right. The middle triple takes three hits from the pink zag guardian. The plain guardian and the left tile each supply one match. A complete braid adds two more from the right, giving four defense. A partial braid adds zero, leaving the triple at its base defense of three. The tie sends it back to hand. Removing the zag guardian lets the same partial braid win. Removing the plain guardian prevents every win through par.

- In **Moon Pass**, both paths lead to the blue flower. Each landing has one occupied neighbor. On the left, a single blue zag ties the one-ring tile’s defense and the Crescent Moon saves it. On the right, two blue zags on one guardian overpower it and send it back to hand. Adding a neighbor before leaving the left pass also cancels the save. Removing the emblem eliminates every win through par.
- In **The Stronger Bond**, the braid matches the plain guardian for two. The friendly single adds the third point needed to survive two opposing zag hits. Replacing the braid with plain rings eliminates every win through par.
- In **The Night Garden**, all four lanterns accept any tile. On move six, try each braid at the left lantern. The friendly braid supplies two matches and the plain guardian adds one. The green and pink double takes two hits and survives. The triple also carries orange, so the third zag hits and the tie sends it back to hand. Removing just that zag allows the old seven-move arrangement to win with a neutral middle contact.

## Warm-ups and One New Rule

The catalog has 33 distinct boards and 35 deals. **Warm-ups** includes the first four rows below, then First Bloom (`bloom`, par 4). First Bloom also opens Beginner and has a single personal best. **One New Rule** follows the remaining six rows in order. All three tracks allow skipping and replay.

[The test verifier](../apa-kan/core/src/puzzle/verify.rs) loads each puzzle by key and explores every legal ADD, MOVE, SWAP and CLAIM through par. It uses `Game::legal_actions`, `Game::apply` and the game's solo victory check. The bounded breadth-first search rejects any earlier win. It merges identical positions at their first depth and retains every shortest action sequence reaching them, including distinct initiators for the same swap. The visited count includes the initial state, failures and wins. It distinguishes complete tiles and owners on the board and in both ordered hands, the player to move, terminal outcome and each origin restriction with its age. These boards have only fixed opponents and the bound stays below the turn limit.

**Shortest** counts winning action sequences. **Raw** gives the legal action count before each action of the witness below. **Choices** gives the corresponding count of distinct successor positions. **Max** is the largest such count. A **fork** is a position on the witness with at least two distinct successors. Undo, Retry and camera inputs cost no puzzle actions. The search runs only in tests.

| Key | Mechanic | Sites | Hand | Par | Shortest | Raw | Choices | Max | Forks | States | Example mistake |
|---|---|---:|---:|---:|---:|---|---|---:|---:|---:|---|
| `sprout` | One step | 3 | 1 | 2 | 1 | 1 1 | 1 1 | 1 | 0 | 3 | Try to skip past the flower. |
| `stones` | Exact stride | 3 | 1 | 2 | 1 | 1 1 | 1 1 | 1 | 0 | 3 | Stop on the middle site. |
| `fork` | Choose a path | 5 | 1 | 3 | 1 | 1 2 1 | 1 2 1 | 2 | 1 | 6 | The right branch adds a move. |
| `colors` | Match goals | 3 | 2 | 4 | 2 | 2 1 1 1 | 2 1 1 1 | 2 | 1 | 9 | Try to land pink on blue. |
| `crossing` | Occupied step | 3 | 1 | 2 | 1 | 1 1 | 1 1 | 1 | 0 | 3 | Try to land on the guardian. |
| `beside` | Friendly support | 3 | 2 | 4 | 1 | 2 1 1 1 | 2 1 1 1 | 2 | 1 | 6 | Place the double before its helper. |
| `exchange` | Friendly swap | 4 | 2 | 5 | 3 | 4 1 1 1 1 | 4 1 1 1 1 | 4 | 1 | 35 | Try to walk the two-mark tile to a flower. |
| `thorn` | Zigzag pressure | 5 | 1 | 3 | 1 | 1 2 1 | 1 2 1 | 2 | 1 | 4 | Expose blue on the left path. |
| `dew` | Bead pressure | 4 | 2 | 4 | 2 | 2 2 1 1 | 2 2 1 1 | 2 | 2 | 13 | Place the blue bead beside green. |
| `weave` | Full braid | 3 | 3 | 5 | 2 | 3 2 2 1 2 | 3 2 2 1 2 | 3 | 4 | 16 | Try to move the triple before both ends are filled. |

### Two design exceptions

The target for One New Rule was at most three choices per action and two forks per route. Four puzzles meet both targets. Two keep additional legal choices.

- **Change Places** has four opening ADDs because either tile can start on either of two sites marked +. These two starts let the single approach the double from the opposite side. The double needs help to leave and its stride alone cannot reach either flower from a start. Once the double starts on site 0, the remaining four actions are forced. The distance estimate gives four actions, while exhaustive search proves the required swap raises the minimum to five.
- **Woven Bridge** has four forks on only three sites. The first tile, the choice between equivalent ends and the second tile each count as a fork. At the final step the first tile can return to the start because two actions have passed. Both ends need a positive contact, so the three-tile hand keeps the center placement meaningful. The two mirror solutions and all 16 reachable positions count separately.

### Winning routes

`A0→1` adds the first remaining tile to site 1. Hand indices and site numbers start at zero. `M1→2` moves from site 1 to site 2 and `S2→0` initiates a swap at site 2. The [Warm-ups](../apa-kan/core/src/puzzle/verify/first_steps.rs) and [One New Rule](../apa-kan/core/src/puzzle/verify/one_rule.rs) fixtures execute the new routes and their contrasts. The [browser replay](../packaging/web/smoke/playlists.mjs) includes First Bloom.

| Puzzle | Action sequence |
|---|---|
| Sprout | `A0→0 M0→1` |
| Stepping Stones | `A0→0 M0→2` |
| The Fork | `A0→0 M0→1 M1→3` |
| Two Colors | `A0→0 M0→1 A0→0 M0→2` |
| First Bloom | `A0→0 M0→3 A0→0 M0→4` |
| Blue Crossing | `A0→0 M0→2` |
| Side by Side | `A0→0 M0→1 A0→0 M0→2` |
| Change Places | `A0→0 A0→1 M1→2 S2→0 M0→3` |
| Thorn Path | `A0→0 M0→2 M2→3` |
| Dewdrop | `A0→0 M0→2 A0→0 M0→1` |
| Woven Bridge | `A0→0 M0→1 A0→0 M0→2 A0→0` |

The Fork also accepts `A0→0 M0→2 M2→4 M4→3` in four moves. Two Colors accepts either color first. Changing only the guardian color blocks Blue Crossing. On Side by Side the same double cannot move alone. Every shortest Change Places route uses a swap. The exposed tile returns to hand after the zigzag hit on Thorn Path or the unmatched bead on Dewdrop. Woven Bridge requires a positive link at each end. In a controlled variant, changing one color of the central braid makes one contact neutral and prevents the win without adding pressure.

## Original thirteen deals

| Deal | Minimum actions | Compatible finishes | Finishes at distance bound | Difficulty |
|---|---:|---:|---:|---|
| First Bloom | 4 | 1 | 1 | Beginner |
| Twin Buds | 5 | 1 | 1 | Beginner |
| Lantern Brook | 6 | 2 | 2 | Beginner |
| Heron Ford | 7 | 1 | 1 | Intermediate |
| Sun Fan | 8 | 1 | 1 | Intermediate |
| Star Halo | 9 | 8 | 2 | Intermediate |
| Lily Delta | 16 | 1 | 1 | Tricky |
| Moon Bridge | 12 | 10 | 10 | Tricky |
| Firefly Ring | 13 | 96 | 32 | Hard |
| Peacock Court | 18 | 1 | 1 | Hard |
| Crown Ascent 1 | 32 | 16 | 16 | Expert |
| Crown Ascent 2 | 36 | 8 | 2 | Expert |
| Crown Ascent 3 | 39 | 4 | 4 | Expert |

Finishes count distinct assignments of tiles to goal sites, ignoring reachability. Different move sequences can reach the same layout. The loop enumerator visits each placement once per start and direction. The table divides the raw counts by eight for Star Halo and twelve for Firefly Ring.

Each tile earns one point for entering play plus the distance from the nearest spawn divided by its stride, rounded up. Counted traversal makes every move worth at most one more point. Adjacent swaps can raise only one of the two distances, and captures decrease the total. The smallest sum across compatible layouts gives a lower bound on the number of actions.

All thirteen deals have legal replays that attain the bound. The Crown Ascent solver interleaves the eight climbs to bring helpers into position. Each of the other boards has a replay in `puzzle_art`. The engine checks support, traversal, captures, the return window and puzzle-specific win conditions on those routes.

The Beginner puzzles introduce exact strides, one helper for a double ring and a three-tile bridge. The Intermediate puzzles add a guardian, two helpers for a triple ring and a four-tile loop. Each puzzle adds one action to par.

Difficulty is a design estimate. A route of 30 or more actions with eight assigned leaves is Expert. A moving patrol or a six-tile enclosing loop is Hard. The shorter fixed-channel and five-tile bridge challenges are Tricky. These labels have no human completion-rate data behind them.

Run the proofs and the matching legal replays with

```sh
cargo test --locked -p apa-kan-core --lib puzzle:: -- --nocapture
cargo test --locked -p apa-kan --no-default-features --lib puzzle_art::
```

For the new table alone, run `cargo test --locked -p apa-kan-core --lib puzzle::verify:: -- --nocapture --test-threads=1`. For a locally served [optimized web build](../packaging/web/README.md), set `SMOKE_URL` to its origin and run `SMOKE_PLAYLISTS=1 SMOKE_PUZZLES=1 SMOKE_TUTORIAL_ONLY=1 node packaging/web/smoke/smoke.mjs`. Chromium emulates phone input through all three tracks and the six prior Beginner and Intermediate boards.

## Optional first-time observation

With consent, give a new player a fresh profile and ask them to reach a flower, then try the next board independently. Avoid demonstrating a move. For each board record device and input, unaided completion, rejected attempts and legal detours, Undo or Retry use, and whether they opened Hint or Help. Ask what they expected at the first confusing point and note their own words. Separate any completion after coaching from unaided results. The search counts measure available options. They cannot establish how difficult a board feels to a new player.

## Tactics

Choose **Tactics** from the mode tutorial chooser or **Tutorials**. The five steps cover the last draft pick, the shared graveyard, a two-color braid, a bead tie and a Carving trade. The exercise uses disposable positions and stores progress separately. Run the compiled web test with the existing smoke driver and `SMOKE_TUTORIAL=tactics SMOKE_TUTORIAL_ONLY=1`.
