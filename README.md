# Apa Kan

A turn-based game of colors and adjacency on an 8-petal rosette, built with Rust and Bevy 0.19.1.

The Bevy client uses `apa-kan-core` for rules, bots, replay and clocks. New head-to-head games use J7 with Crown, Seed and Bulb and separate budgets of 22 construction points and 22 movement. The local lobby defaults to five minutes per side.

See [hosted multiplayer](apa-kan/net/README.md) for two-player setup, signed bench selection, WebSocket delivery, optional direct previews and measurements.

## Playing in the app

**Learn by playing** starts with a one-step move. After three moves, play **First Steps** or keep learning about paths, helpers and contacts. Open **Tutorials** from any menu to start, resume or replay Basics, Puzzles, Head-to-Head or Tactics. Practice runs locally and leaves your collection, games and scores alone. See the [walkthrough and reset instructions](docs/tutorial/README.md).

**Puzzles** recommends The First Petal on the first visit. Swipe through Featured or open Playlists to browse 33 boards by topic or difficulty. **Continue** starts the first unsolved board. You can play any board at any time. First Bloom shares one best score across Warm-ups and Beginner. Revisit solved boards under Completed. Personal bests are stored on this device.

**Head-to-Head** starts with all eleven tiles ready to play. Review your active deck before starting. Local hand-off and bot games give the second seat its own automatic eleven. Local and bot games support 5 minutes, 2 + 1 and untimed play. Challenges are untimed.

Choose **Explore all placements** in the lobby, or open **Patterns** during a match. Select a family and step through its legal sites for either player. The graveyard shows the shared recovery queue. Use the arrows to review moves and **Live** to resume.

**Tiles → Collection** shows the 27 tiles in your starter collection. Filter by ring count and inspect a tile to see its character, rings, marks, emblem and cost.

**Tiles → Decks** lets you [save multiple named decks](docs/decks/README.md) on this device. Choose **New deck** or **Edit active**. Tap a portrait to inspect it, or use the action below it to change the deck. Finish with **Save and use** (**Save** on phones). The browser asks for a name when you save. On desktop builds, type while editing and use Backspace to erase. Select a saved name to make that deck active. If you have no valid saved selection, the game supplies a legal eleven. Starter and owned collections have separate lists.

**Settings → Tile display** saves your choice on this device. Characters puts the portrait in the middle, the emblem at the top and marks along the lower rim. Minimal centers the dots or triangles. Both keep the edge patterns that show how neighboring tiles interact.

**Settings → Ring palette** starts on Mosaic. Try Bright, Orchid or Fresco with either rim style. The colors are the same on white and Pine pieces. Your choice stays on this device and leaves your deck and the rules unchanged.

A half arc shows what a tile can do toward an empty site. An uninterrupted path between tiles means a match. An open diamond marks a winning mismatch and a circle means zero. Select a tile to focus on its contacts. In puzzles, a translucent wash keeps the artwork visible under the paths.

Hold or double-click a tile to enlarge it. You can also choose **Inspect tile** and select a tile, or use Tab and Shift+Tab to move between tiles and Enter to inspect in Head-to-Head. In solo puzzles, Tab also reaches empty sites. Press I on a tile to inspect it, or Enter or Space to play. Close with Escape or **Close**. Inspection leaves the position and selection alone. Match clocks continue to run.

### Playing on a phone

Swipe left or right across the collection, deck or either hand to see more tiles. The arrows do the same thing. The deck editor shows the current cost and ring counts.

During a match, pinch the board to zoom and drag to pan. **Fit** restores the whole board. **Last move** finds the latest play. **Focus tile** shows the selected tile and its options, or available starting sites for a tile in your hand. When a pattern is at stake, clear your selection and tap **Focus Hold** to see it.

## Solo puzzles

Choose **Puzzles**, select a tile from your hand and place it on a **+**. Select the tile again to see where it can move. Tap an empty flower to see what belongs there. An open center accepts any color. Move exactly one step per dot or triangle. On boards with colored goals, match any ring to the center of each goal. To pass through an occupied spot, your tile must share a color with that tile and have the same number of rings or fewer. The occupied spot costs one step, and you must land on an empty spot. Each placement, move or swap counts toward par. You can keep playing past it.

Puzzles and Head-to-Head use J7 contacts. On each edge the strongest match and strongest pressure cancel if equal. Otherwise the larger value counts in full. Add positive scores to the ring count for defense. Pressure must exceed defense to remove a tile. Crescent Moon adds one defense with exactly one occupied neighbor.

Each extra ring needs a different friendly helper at the starting site. For support, ignore plain misses and incomplete braids and count a satisfied bead as a match. A friendly contact that matches or ties under this test helps the mover leave, even when the edge shows pressure. A single plain ring can start a swap with an adjacent friendly tile. After a move or swap, each displaced tile must wait two more actions before returning to its previous site.

The color names below use the default Mosaic palette.

| Board | Challenge | Par |
| --- | --- | --- |
| The First Petal | Choose a start exactly two steps from the flower. | 2 |
| Two Roads | Cross each guardian with the tile that shares its color. | 4 |
| A Helping Hand | Place a neighbor beside the double before it departs. | 4 |
| Strange Company | Both blue doubles survive. Which one helps orange move? | 6 |
| Thorn Narrows | Choose a safe bank for each color beside the zags. | 6 |
| Morning Dew | Find the bank where the bead matches its neighbor. | 5 |
| Moon Pass | Cross with the Crescent Moon while the flank is empty. | 5 |
| Trading Places | Start the swap with the plain single to move the double onto a flower. | 7 |
| Loose Threads | Fill all three lanterns. Defend the middle tile against three zag hits. | 4 |
| Three Sisters | Support the triple with two distinct friendly neighbors. | 6 |
| The Stronger Bond | Complete the braid to survive four pressure. | 7 |
| The Night Garden | Fill four lanterns and survive the zags on the left. | 6 |
| Sprout | Move one step to the flower. | 2 |
| Stepping Stones | Count the middle site on a two-step walk. | 2 |
| The Fork | Choose the path that reaches the flower. | 3 |
| Two Colors | Match two tiles to their flowers in either order. | 4 |
| First Bloom | Match your two tiles to the two flowers. Both tiles start at the same +. | 4 |
| Blue Crossing | Count the occupied site as a step. | 2 |
| Side by Side | Help the double ring leave the start. | 4 |
| Change Places | Swap adjacent tiles to reach the flowers. | 5 |
| Thorn Path | Keep clear of the lapis zigzag. | 3 |
| Dewdrop | Keep two unmatched beads apart. | 4 |
| Woven Bridge | Complete a braid to connect both lanterns. | 5 |
| Twin Buds | Leave the emerald helper beside the double ring until the double ring moves. | 5 |
| Lantern Brook | Connect the lanterns with a chain of three tiles. | 6 |
| Heron Ford | Cross the guardian on its plain lapis ring and reach three flowers. | 7 |
| Sun Fan | Arrange two helpers for the triple ring on each move. | 8 |
| Star Halo | Link four tiles in a loop around the star. | 9 |
| Lily Delta | Reach four lilies. Use sky to pass the left guardian and lapis to pass the right. Give the gold and lapis tile a helper at each stop. | 16 |
| Moon Bridge | Join the two lanterns with one unbranched chain of five tiles. | 12 |
| Firefly Ring | Close one six-tile loop around the firefly. A loop off to one side leaves the firefly outside. | 13 |
| Peacock Court | Reach five feather eyes while a rival patrols the central fan alongside a fixed guardian. | 18 |
| Crown Ascent | Route eight tiles from six roots through the forks of the Tree of Life. There are no opponents. **Next deal** cycles through three hands and sets of leaf colors. | 32, 36, 39 |

On **Woven Bridge**, **Lantern Brook**, **Moon Bridge**, **Star Halo** and **Firefly Ring**, build the pattern using your whole hand. On **Loose Threads** and **The Night Garden**, keep every lantern occupied at once. On the other boards, fill every flower or leaf at once. Uncolored flowers accept any tile. Neighboring tiles link when both score more matches than conflicts. Mint paths mark mutual links on bridges and loops. As in Head-to-Head, green circles show added defense or zero, and red diamonds show pressure. The number stays visible during a capture. On a bridge, the chain must start and end on the lanterns. On a loop, every tile needs two links and the loop must surround the center. Hold or double-click a tile to inspect its rings.

- A plain ring can match the same color on a neighboring tile.
- A bead adds pressure when unmatched. Satisfying it clears that penalty. The bead itself adds no defense.
- A braid needs the exact count of each of its colors on one neighbor. A failed braid or plain miss contributes one pressure candidate.
- A zigzag ring creates a conflict with its own color. It cannot supply a match.

Your tiles have **ivory backs**. Tiles with **charcoal backs** stay in place. A **red-backed** rival moves one step after each of your actions if it can. It prefers captures, then approaches your tiles. A captured tile returns to your hand. Opponents affect connected edges and cannot be swapped or claimed. Tap one to inspect it. Finishing the puzzle wins before the rival can reply.

**Undo** (U or Z) reverses your action and the reply together. **Retry** (R) restarts the same deal. Pinch or scroll to zoom, drag with a finger or the right mouse button to pan, and use **Recenter** (F) to see the whole board.

Open `/#/puzzles?play=bridge` on the web or use `--puzzle bridge` on desktop. The [twelve First Steps keys](docs/puzzle-bounds.md#first-steps) start with `petal`. The Warm-ups keys are `sprout`, `stones`, `fork`, `colors` and `bloom`. One New Rule uses `crossing`, `beside`, `exchange`, `thorn`, `dew` and `weave`. The remaining keys are `twin`, `brook`, `ford`, `fan`, `halo`, `delta`, `loop`, `plume` and `crown`. The original `grove` alias still works. The desktop client also accepts a puzzle TOML path.

[Moon Bridge](apa-kan/core/puzzles/bridge.toml) uses `goal = { kind = "bridge", ends = [0, 1] }`. [Firefly Ring](apa-kan/core/puzzles/loop.toml) uses `goal = { kind = "loop" }` and puts the firefly at the board origin. Each link requires a positive contact in both directions. A solo crown asks you to fill the marked sites. The competitive Crown is a five-site formation you must hold through a reply. Omit crown slots when using either pattern.

To author a board, see [Lily Delta](apa-kan/core/puzzles/delta.toml) or [Peacock Court](apa-kan/core/puzzles/plume.toml). Each optional `[[opponents]]` entry specifies a starting `node`, a `colors` list of one to three rings and a `kind` of `"fixed"` or `"bot"`. Single-ring files can still use `color`. The optional `zags` and `beads` lists mark all rings of each listed color. Each color can have only one marking. Set `capture` to `"dot"` or `"triangle"` for the mark shape. A fixed tile can have one to three marks (`dots`), and a bot has one. A bot's optional `patrol` lists allowed nodes including its start. Without a patrol it can use any adjacent empty non-goal node. Bots resolve in file order. Set the optional top-level `par` to a verified action count.

## How to play

**Make a formation and keep its exact sites through one opposing reply.** Each player has 15 winning sets on Rosette 8.

| Pattern | Five required sites | Placements per player |
|---|---|---:|
| Crown | Three consecutive outer tips and the two shoulders between them | 5 |
| Seed | Three consecutive inner sites and the two shoulders between them | 5 |
| Bulb | From a Seed, replace the middle inner site with the outer tip between the same shoulders | 5 |

For example, Crown uses 10, 11, 13, 14 and 15. Seed uses 9, 11, 12, 14 and 16. Bulb uses 9, 11, 13, 14 and 16. The center is never required.

Your own home sites never count. P1 starts on 17–20 and P2 on 5–8. The other player's home sites can count. If you make several formations, keeping any one of the original sets wins.

**Build an eleven-tile deck.** Choose eleven physical tiles from your collection before the match. Each copy can be used once. Each tile costs its physical ring count, plus one for Crescent Moon, Carving or Blocker, minus one for Rosette, with a floor of zero. Spend at most 22 points. Separately, total all movement marks (dots and triangles) across the eleven tiles. The limit is 22. Count every physical ring toward its color limit of five and every zag, braid or bead toward its own type limit of six. A discounted ring still counts. Reserve tiles stay out of play.

**Take one action.** Alternate from the start. Each player owes three opening ADDs while legal.

* **ADD** a tile from your bench to an empty home site. A placement that immediately overwhelms that tile must also remove an enemy.
* **MOVE** exactly the number of marks on the tile, ending on an empty site. Do not reuse an edge. Crossing an occupied site costs a step and requires a shared normal color and at least as many rings on the crossed tile as on the mover. Blocker prevents traversal. A mover needs one fewer distinct supporting friends than it has rings. A friend supports when the mover's strongest match is at least its strongest mismatch on that contact, including zero against zero. Movement support still counts matched beads and ignores failed normals and braids. Check support separately from the printed pressure score.
* **SWAP** a tile with one normal ring and no other rings with an adjacent tile of either owner.
* **RECOVER** the oldest casualty in the shared graveyard onto your bench as your tile. The deck limits no longer apply. Recovery leaves all contacts alone.

A tile may not land on a site it left in either of the last two completed actions, even after changing owners. This applies to both tiles in a swap. Every action ages the restriction.

**Resolve contacts.** On each printed arc, compare the strongest match and strongest mismatch. Only the stronger magnitude scores, in full. A tie scores zero. A normal color matching a non-zag gives one. The largest fulfilled exact braid gives its size, including one-slot braids. A failed normal or braid channel contributes one mismatch each. A matched bead itself adds zero and unmatched beads contribute their combined count to mismatch. Sum hitting zags on both ends. When this sum is positive, Carving at either end increases it by one for both tiles, once per arc. Count both printed arcs between the center and an inner site.

Add the positive circles to the tile’s physical ring count for defense. Neutral circles show zero. Add up the magnitudes of the negative diamonds for pressure. A tile falls only when pressure exceeds defense. Crescent Moon adds one defense with exactly one occupied neighbor. A MOVE that captures an enemy adds one defense to the mover for that landing only. Check the landing site and neighbors, or both such areas for a swap. Remove casualties simultaneously. A triangle action discards enemy losses and sends friendly losses to the graveyard. A circle reverses this. Then simultaneously flip each surviving tile surrounded entirely by enemies. Flips do not cascade.

**Finish the turn.** Check surviving Holds before elimination. A player without a tile on the board or bench can still recover from a nonempty graveyard. Record the mover's formations and hand over. A player with no legal action loses. The third occurrence of a position or the 200th action draws the game if no earlier result applies.

## Run

```bash
nix develop
cargo run -p apa-kan
```

Native Android and iOS builds are paused. The [Android](android/README.md) and [iOS](packaging/ios/README.md) wrappers remain available for local development.

Web (Bevy WebGL2 on `wasm32-unknown-unknown`; no Dioxus chrome):

```bash
packaging/scripts/build-web.sh
packaging/scripts/serve-web.sh   # http://127.0.0.1:8080/
```

Hash routes (`#/h2h`, `#/game/<id>`) work on any static host. Path routes need a SPA fallback; see [`packaging/web/README.md`](packaging/web/README.md). Bot search is time-sliced (~8 ms per frame) so the tab stays responsive.

### Local matches

```bash
cargo run --locked -p apa-kan -- --no-shell --bot1 human --bot2 human --seed 42
cargo run --locked -p apa-kan -- --no-shell --bot1 human --bot2 minimax --seed 42
cargo run --locked -p apa-kan -- --no-shell --bot1 minimax --bot2 minimax --seed 42
```

Add `--skip-setup` for automatic benches. Use `--shell` for puzzles or online play. For a reproducible headless game, both seats run exactplay minimax with search pick, 33,000 nodes and 650 iterations.

```bash
cargo run --locked --release --no-default-features -p apa-kan --bin apa-kan-bench -- --seed 42 --games-log match.jsonl.gz
cargo run --locked --release --no-default-features -p apa-kan --bin apa-kan-analyze -- match.jsonl.gz
```

## Capturing game logs

Human-vs-bot (and bot-vs-bot) games in the playable app write a reconstructable JSONL log **by default**, the same schema `apa-kan-bench` uses. The path is printed to stdout when the game starts (`game log: ...`).

**Where the file goes**

1. `--games-log /path/to/game.jsonl` writes that file.
2. Else `APA_KAN_GAME_LOG=/path/to/game.jsonl` (or `APA_KAN_GAME_LOG=off` to disable).
3. Else `$APA_KAN_GAME_LOG_DIR/` if set.
4. Else `$XDG_DATA_HOME/apa-kan/logs/` (fallback `~/.local/share/apa-kan/logs/`, then `./apa-kan-logs/`).
5. Filename: `apa-kan-<unix>-seed<N>.jsonl`.

`--no-games-log` disables capture. Screenshots skip logging.

Use `apa-kan-analyze` on completed v3 JSONL or gzip recordings. The client verifies the seeded collections, ordered draft, opening, legal moves and final result. Earlier experiments require their original engine. See the [immutable #178 results and replay instructions](https://github.com/ramate-io/apa-kan/blob/7073baff52caf0a7ee0eca7d278d4cf672fddba9/apa-kan/game/benchmark_results/pattern_sprint/RESULTS.md). Signed hosted histories have a separate [compatibility path](apa-kan/net/README.md#deployment-and-rollback).

## Test

```bash
RUSTFLAGS=-Dwarnings cargo check --workspace --all-targets
cargo test --workspace
cargo test -p apa-kan-core
cargo fmt --all -- --check
```

## License

Copyright © 2026 Ramate LLC. All rights reserved.

This software is made available under the Apa Kan Source-Available License. See [LICENSE.md](LICENSE.md) for details.
