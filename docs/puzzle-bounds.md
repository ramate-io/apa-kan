# Puzzle checks under J7

All 35 deals use J7 contact scoring. For each edge compare the largest match and pressure candidates. Equal candidates cancel. Otherwise only the larger value counts. Defense is rings plus positive contacts, with one extra for Crescent Moon beside exactly one occupied site. Pressure must **exceed** defense. A capturing MOVE in Head-to-Head gains one temporary defense. Solo guardians and patrols are immune.

Movement support uses a separate comparison at the origin. Ignore failed normal and braid channels and include matched beads. Each distinct friendly neighbor that matches or ties under that comparison helps once. A move or swap blocks each displaced tile from returning to its origin for two more actions. Solo keeps its own objectives, hands and turns. Existing completions stay in their playlists, with earlier scores kept separately on revised deals.

Puzzle opponents cannot be swapped. A guardian stays in place. After each successful nonwinning action a patrol moves if it can. This response is part of the same action. Captured player tiles return to their owner. Heron Ford’s guardian admits blue through its plain ring and blocks orange with its zigzag. Lily Delta’s guardians have blue and pink zigzags. The Peacock Court patrol has an orange zigzag. Their plain rings allow compatible tiles through.

## First Steps

The twelve puzzles use their own score keys. The original five are now **Warm-ups**. Selecting an older saved First Steps board continues in Warm-ups. Both playlists accept over-par wins.

The [course tests](../apa-kan/core/src/puzzle/verify/course.rs) replay one winning route per board. The bounded search checks for shorter wins and counts the shortest sequences, including branches where a removal can be claimed.

| Key | Lesson | Par | Shortest |
|---|---|---:|---:|
| `petal` | Choose a start exactly two steps from the flower. | 2 | 1 |
| `roads` | Cross a guardian with a shared plain color. | 4 | 2 |
| `helping` | Place a neighbor beside the double before it departs. | 4 | 1 |
| `company` | Compare equal survival with different movement support. | 6 | 8 |
| `narrows` | Choose a safe bank for each color beside the zags. | 6 | 2 |
| `morning` | Compare plain and beaded blue beside green. | 5 | 4 |
| `moon-pass` | Compare two and three hits with the same Crescent Moon. | 5 | 1 |
| `trading` | Start the swap with the plain pink single. | 7 | 98 |
| `threads` | Survive three zag hits with a full braid. | 4 | 2 |
| `sisters` | Support the triple with two distinct friendly neighbors. | 6 | 10 |
| `bond` | Complete a braid to tie four pressure. | 7 | 5 |
| `night-garden` | Fill four lanterns and defend the left one against matching zags. | 6 | 66 |

The course uses the standard movement and scoring rules. Each comparison can be replayed with Undo.

- In **Two Roads**, either two-dot tile can reach a flower across the guardian with the same plain color. The other guardian blocks passage. The occupied site counts as one step.
- In **Strange Company**, try both blue doubles at 1 beside orange at 0. Each survives two pressure against two defense. The plain miss permits support. The unmatched bead blocks it. Only the plain helper enables 0 → 3.
- In **Thorn Narrows**, the wrong bank gives two pressure against one defense. The safe bank gives one. Placing the next tile too soon adds another miss. Finish the first crossing first.
- In **Morning Dew** and **Dewdrop**, two unmatched beads on the same edge give two pressure. The plain blue single beside the green bead takes just one and stays. Remove only the guardian’s bead and the blue bead survives too. The short bank in Morning Dew has a plain blue match. It satisfies the blue bead and supplies the positive score.
- In **Trading Places**, bring each pink single beside the same double. Only the plain single can initiate. All 98 shortest action sequences require a swap. They include both sides of the board and different placement orders.
- In **Loose Threads**, either triple supports the double’s departure. Save the complete braid for the middle. Three rings plus two defense beat three pressure. The partial braid adds one pressure instead, so the triple returns at four against three. Removing the sentry lets that order win by occupancy.
- In **Moon Pass**, two blue zags tie the single’s two defense with Crescent. Three zags overpower it. Adding a second neighbor removes the bonus. Without Crescent no solution exists through five.
- In **The Stronger Bond**, three zags and Carving give four pressure. The other guardian covers both braid colors. Its pink bead cancels a plain match, but the braid scores two. The friendly blue single provides support without adding pressure. Orange adds a fifth pressure. Replacing the braid with plain rings or replacing blue with orange prevents every win through seven.
- In **The Night Garden**, the friendly braid adds two defense. The double survives three pressure against four defense. Two orange zags plus Carving add three hits against the triple. It falls at six against five. A blue zag on that same sentry also blocks the blue single. All 66 shortest wins put the braided double at 0 and the triple at 1. Remove the carved sentry and the triple can stay, allowing the seven-action recovery.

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

The Fork also accepts `A0→0 M0→2 M2→4 M4→3` in four moves. Two Colors accepts either color first. Changing only the guardian color blocks Blue Crossing. On Side by Side the same double cannot move alone. Every shortest Change Places route uses a swap. The exposed tile returns to hand after the zigzag hit on Thorn Path or the unmatched bead on Dewdrop. Woven Bridge requires a positive link at each end. In a controlled variant, changing one color of the plain middle tile makes one contact neutral and prevents the win without adding pressure.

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

All thirteen deals have legal replays that attain the bound. The Crown Ascent solver replays a fixed interleaving for each deal and rejects any removal. Each action passes through the engine before the route is returned. Each of the other boards has a replay in `puzzle_art`. The engine checks support, traversal, captures, the return window and puzzle-specific win conditions on those routes.

### Crown Ascent witnesses

These schedules retain all three hands, assigned leaves and pars. The search for deal three considered both shortest assignments of the blue tiles and alternative exact-stride stops. Moving the double through 49 and holding the green single at 38 gives the triple two helpers at 37. The solver [stores original hand slots](../apa-kan/core/src/puzzle/crown.rs). The replays here use the compacted hand index at each ADD.

Timings are single unoptimized Linux test runs on the candidate based on `0389c00e`. They include constructing and validating the schedule, excluding the separate test replay. Runtime varies with machine load.

**Deal 1** · 32 actions · 21.1 ms

`A1→10 A0→0 A4→11 M11→34 A4→11 A2→5 A2→6 M5→44 M0→3 A1→0 M3→39 M39→59 M0→3 M3→28 M28→56 A0→5 M5→23 M44→51 M23→21 M21→43 M43→54 M54→55 M6→46 M46→53 M11→49 M10→48 M48→63 M34→36 M36→60 M60→61 M49→39 M39→58`

**Deal 2** · 36 actions · 13.2 ms

`A0→10 A1→0 A2→11 M11→49 A2→11 M11→47 A3→11 M47→48 M10→47 M47→37 M48→62 M62→70 M70→63 M11→32 A0→10 M0→44 A1→6 M44→51 M6→46 M46→53 M32→28 M10→32 M28→55 M32→28 M28→56 A0→10 M10→34 M34→33 M33→36 M37→59 M36→37 M37→60 M60→69 M69→61 M49→39 M39→58`

**Deal 3** · 39 actions · 30.5 ms

`A3→10 A3→11 M11→47 M47→33 A0→12 A1→0 M10→47 A2→10 M47→49 M33→36 M36→37 M37→38 M12→48 A1→11 M10→47 M47→37 M37→61 M38→39 M49→38 M38→59 M39→57 M57→67 M67→58 M48→63 M11→34 M34→32 M32→43 M43→54 M54→55 A0→6 M6→46 M46→28 M28→56 M0→44 M44→51 A0→6 M6→45 M45→52 M52→53`

The Beginner puzzles introduce exact strides, one helper for a double ring and a three-tile bridge. The Intermediate puzzles add a guardian, two helpers for a triple ring and a four-tile loop. Each puzzle adds one action to par.

Difficulty is a design estimate. A route of 30 or more actions with eight assigned leaves is Expert. A moving patrol or a six-tile enclosing loop is Hard. The shorter fixed-channel and five-tile bridge challenges are Tricky. These labels have no human completion-rate data behind them.

Run the proofs and the matching legal replays with

```sh
cargo test --locked -p apa-kan-core --lib puzzle:: -- --nocapture
cargo test --locked -p apa-kan --no-default-features --lib puzzle_art::
```

For the new table alone, run `cargo test --locked -p apa-kan-core --lib puzzle::verify:: -- --nocapture --test-threads=1`. For a locally served [optimized web build](../packaging/web/README.md), set `SMOKE_URL` to its origin and run `SMOKE_PLAYLISTS=1 SMOKE_PUZZLES=1 SMOKE_TUTORIAL_ONLY=1 node packaging/web/smoke/smoke.mjs`. Chromium exercises mouse and emulated touch input through all three tracks, plus phone input on six Beginner and Intermediate boards. Set `SMOKE_TUTORIAL=play` to follow the Crown Ascent link, cycle through all three deals and solve the third at par.

## Optional first-time observation

With consent, give a new player a fresh profile and ask them to reach a flower, then try the next board independently. Avoid demonstrating a move. For each board record device and input, unaided completion, rejected attempts and legal detours, Undo or Retry use, and whether they opened Hint or Help. Before revealing the result in Strange Company, ask which tiles will survive and which can move. Record the predictions separately. Separate any completion after coaching from unaided results. The search counts measure available options. They cannot establish how difficult a board feels to a new player.

## Tactics

Choose **Tactics** from the mode tutorial chooser or **Tutorials**. The five steps cover the last draft pick, the shared graveyard, a two-color braid, a bead tie and a Carving trade. The exercise uses disposable positions and stores progress separately. Run the compiled web test with the existing smoke driver and `SMOKE_TUTORIAL=tactics SMOKE_TUTORIAL_ONLY=1`.
