# Apa Kan

A turn-based game of colors and adjacency on an 8-petal rosette, built with Rust and Bevy 0.19.1.

Rules, bots, JSONL replay, and match clocks live in `apa-kan-core` (`apa-kan/core`). The `apa-kan` crate is the Bevy client (display and in-match UI) and depends on core; core does not depend on Bevy. Default games stay unclocked. Optional Fischer 5+0 / 2+1 clocks are a match axis, not a `RuleSet` knob.

## Playing in the app

**Head-to-Head** opens the match options. Choose Control or Capture for a casual local or bot game. Capture uses the capture-e rules. Open **Graveyard** below the benches to view the piles and recover the oldest eligible tile when allowed. Use the arrows to review moves and **Live** to resume. The current move or capture briefly appears below the turn heading.

**Settings → Tile display** saves your choice on this device. Characters puts the portrait in the middle, the emblem at the top and marks along the lower rim. Minimal centers the dots or triangles. Both keep the edge patterns that show how neighboring tiles interact.

Hold or double-click a tile to enlarge it. You can also choose **Inspect tile** and select a tile, or use Tab and Shift+Tab to move between tiles and Enter to inspect. Close with Escape or **Close**. Inspection leaves the position and selection alone. Match clocks continue to run.

## Solo puzzles

Choose **Puzzles**, select a tile from your hand and place it on a gold starting spot. Select the tile again to see its destinations. Move exactly one step per dot or triangle. On the first three boards, any ring can match the colored center of a goal. To pass through an occupied spot, your tile must share a color with that tile and have the same number of rings or fewer. The occupied spot costs one step, and you must land on an empty spot. Placements and moves both count toward par, and you can keep playing past it.

| Board | Challenge | Par |
| --- | --- | --- |
| Crown Ascent | Route eight tiles from six roots through the forks of the Tree of Life. There are no opponents. **Next deal** cycles through three hands and sets of leaf colors. | 32, 34, 38 |
| Lily Delta | Reach four lilies. A matching two-ring tile can pass through either guardian. A matching three-ring tile can only pass through the one on the right. | 16 |
| Peacock Court | Reach five feather eyes while a rival patrols the central fan alongside a fixed guardian. | 18 |
| Moon Bridge | Join the two lanterns with one unbranched chain of five tiles. | 13 |
| Firefly Ring | Close one six-tile loop around the firefly. A loop off to one side leaves the firefly outside. | 14 |

On **Crown Ascent**, **Lily Delta** and **Peacock Court**, fill every colored goal at once. On **Moon Bridge** and **Firefly Ring**, build the pattern using your whole hand. Neighboring tiles link when both score more matches than conflicts. A mint line lights up along each link. Hold or double-click a tile to inspect its rings.

- A plain ring can match the same color on a neighboring tile.
- A bead rewards a color match and adds a conflict when unmatched.
- A braid needs a neighbor that covers all its colors.
- A zigzag ring creates a conflict with its own color. It cannot supply a match.

Your tiles have **ivory backs**. Tiles with **charcoal backs** stay in place. A **red-backed** rival moves one step after each of your actions if it can. It prefers captures, then approaches your tiles. A captured tile returns to your hand. Opponents affect connected edges and cannot be swapped or claimed. Tap one to inspect it. Finishing the puzzle wins before the rival can reply.

**Undo** (U or Z) reverses your action and the reply together. **Retry** (R) restarts the same deal. Pinch or scroll to zoom, drag with a finger or the right mouse button to pan, and use **Recenter** (F) to see the whole board.

Open `/#/puzzles?play=bridge` on the web or use `--puzzle bridge` on desktop. Replace `bridge` with `loop`, `crown`, `delta` or `plume` for the other boards. The original `grove` alias still works. The desktop client also accepts a puzzle TOML path.

[Moon Bridge](apa-kan/core/puzzles/bridge.toml) uses `goal = { kind = "bridge", ends = [0, 1] }`. [Firefly Ring](apa-kan/core/puzzles/loop.toml) uses `goal = { kind = "loop" }` and puts the firefly at the board origin. These goals use coverage scoring for braids and count all matching channels. Omit crown slots when using either pattern.

To author a board, see [Lily Delta](apa-kan/core/puzzles/delta.toml) or [Peacock Court](apa-kan/core/puzzles/plume.toml). Each optional `[[opponents]]` entry specifies a starting `node`, a `colors` list of one to three rings and a `kind` of `"fixed"` or `"bot"`. Single-ring files can still use `color`. Set `capture` to `"dot"` or `"triangle"` for the mark shape. A fixed tile can have one to three marks (`dots`), and a bot has one. A bot's optional `patrol` lists allowed nodes including its start. Without a patrol it can use any adjacent empty non-goal node. Bots resolve in file order. Set the optional top-level `par` to a verified action count.

## How to play

The board is a 25-node rosette: a **center**, then three rings of eight (inner, spawn, outer). The eight **spawns** have a dot in the middle. When you choose a bench tile, legal landing spots turn gold. No two spawns touch.

**Setup.** Both players start from the same 27-tile collection. Draft an 11-tile public bench: pick 7 in secret, reveal, then pick 4 more from your reserves with the opponent's 7 in view. Leftover reserves are out of the game. You also start with 7 spawn tokens. Each tile has 1–3 colored rings (its **weight** is that ring count). A ring is normal, zag (never matches), bead, or a woven **braid**. A lone heavy on a 1-ring tile is a one-slot braid.

**Opening and turn order.** Player 1 takes two actions, then Player 2 takes two, then you alternate one action at a time.

**On your action** choose one:

- **Add** a bench tile onto an empty spawn. Costs one token.
- **Move** one of your tiles exactly as many steps as its marks. You may pass through an occupied node that shares a normal color if that occupant has at least as many rings as you. You cannot reuse an edge on the path.
- **Swap** a one-ring **normal** with an adjacent occupied tile (yours or theirs). The same pair cannot swap back on the very next action.
- **Claim** any currently overwhelmed tile, yours or theirs. It leaves the board and you gain a token. No token cost.
- **Flip** (only after the second ratchet — see below): turn an opponent's tile to your side. It stays where it is.

Add, move, swap, and flip capture **locally**: the landing tile and its neighbors, if they are overwhelmed. Other overwhelmed tiles sit until someone claims them. Captures from a **dot** tile join your bench; captures from a **triangle** become spawn tokens.

**Scoring and braids.** Neighboring tiles score by color channels — normal, zag, bead, braid — and those channels add. A zag never matches. Beads are their own channel. Only an **exact** braid match scores (a one-slot braid scores +1 when the neighbor has exactly that braid color once). Other matching rings still paint and occupy the space, but they score 0. The two petals between the center and an inner-ring node each count, so that link is scored twice. A tile is **overwhelmed** when its mismatch-minus-match pressure is at least its ring weight.

**The center and rings.** The **control set** is the center plus the eight inner-ring nodes (nine in all). Occupying enough of them wins. The target starts at 5 and can only drop — to 4, then 3, then 2 — as the larger side's material (tiles on the board plus usable tokens) falls. It never rises again. Holding the current target for one of your turns wins. If an action drops the target onto a number that exactly one player already occupies, that player wins immediately.

**Ratchets.** A ratchet fires when the center piece is captured, or when the control target drops without that immediate unique-holder win. The winner is whoever had more material going into the action (then more spawn tokens). A tie awards nothing.

The next action always belongs to the ratchet winner. If the opponent triggered it, that is simply their normal turn with the reward; if you triggered it, you go again. The reward lasts for that one action only. Add and claim stay legal.

- After the **first** ratchet of the game, the winner may **move or swap**. That swap may be any of their pieces with any occupied tile.
- After the **second** ratchet overall (whoever caused it), the winner may **flip, swap, or move** — the same loosened swap, and the flip can target any opponent piece.

**How the game ends.** You win by occupying the current control target, by eliminating the opponent (nothing on the board and nothing left on their bench), or by **lockout**: if the player to move has no legal add, move, swap, claim, or flip, they lose. When both sides are down to at most one piece of material, the lowest remaining pieces decide. Turn 200 is a draw.

**Capture-score experiment** (`--ruleset capture-b`). One switch turns on the capture-score game: you score 1 per opponent piece captured, first to 5 wins, and control, cascade and ratchet wins are off. It also turns on unlimited spawn, the 1-1-1-1 opening, a graveyard with RECOVER, mark routing B, no-immediate-return and repetition-ends. Rules and results are in `apa-kan/game/benchmark_results/capture_score/RULES.md`. The building blocks stay available as separate flags for comparisons: `--objective capture-score`, `--score-target`, `--unlimited-spawn`, `--graveyard`, `--mark-capture-routing off|b`, `--no-immediate-return` and `--repetition-ends`.

**Extremum channels** (`--ruleset capture-e --channel-mode extremum`). Opt-in. Each contact keeps only its strongest ring-type effect (or none on a tie). Live additive scoring is unchanged. Over-the-board reading and screenshots: [`rfc-001-001-009`](rfc/rfc-001-001-009-extremum-channels/README.md).

**Capture-simple** (`--ruleset capture-simple`). Capture E plus extremum plus combined draft caps: at most 17 rings, 5 of any one color, and 6 each of zag, braid, and bead on the 11-tile bench. Emblems take no color slots. RECOVER may exceed a draft cap. Live `capture-e` is unchanged. Over-the-board reading: [`rfc-001-001-010`](rfc/rfc-001-001-010-capture-simple/README.md).

## Locked defaults

Live `RuleSet`, CLI, bots, and UI share this package. `--cascade-winner-swap off` and `--opening 1-1-1-1` are the comparison toggles. `--objective capture-score` is the scoring-mode experiment (control stays the default).

- 2-2-1-1 opening; ratchet reward on (cascade drops count; flips anywhere after the second ratchet)
- Additive channels, braid-only-exact, single braids on, beads separate
- Center↔inner links double-counted; ring weights 4:3:1; color-drift 160
- Same 27-tile start; adjacent normal-only swap with no immediate swap-back
- Local-claim captures; control-cascade endgame; doubles allowed

JSONL missing `cascade_winner_swap` / `opening_double` still replays those logs as off. Engine enums for old scoring, hold-win, and channel variants remain so historical logs reconstruct.

## Run

```bash
nix develop
cargo run -p apa-kan
```

Android (Gradle wrapper, `io.ramate.apakan`): see [`android/README.md`](android/README.md).
CI builds a debug APK on every pull request (`.github/workflows/mobile-android.yml`).

iOS (Mac, unsigned Simulator): [`packaging/ios/README.md`](packaging/ios/README.md). Bundle id `io.ramate.apakan`.

Web (Bevy WebGL2 on `wasm32-unknown-unknown`; no Dioxus chrome):

```bash
packaging/scripts/build-web.sh
packaging/scripts/serve-web.sh   # http://127.0.0.1:8080/
```

Hash routes (`#/h2h`, `#/game/<id>`) work on any static host. Path routes need a SPA fallback; see [`packaging/web/README.md`](packaging/web/README.md). Bot search is time-sliced (~8 ms per frame) so the tab stays responsive.

A plain `cargo run --no-default-features -p apa-kan` is the playtest package (human vs greedy). With a desktop window: `nix develop && cargo run -p apa-kan`. Hot-seat: `--bot1 human --bot2 human`. Watch two bots: `--bot1 mcts --bot2 greedy`. Play against the live search bot with `--bot2 minimax` (default profile `exactplay`). `--think-ms 80` only completes iterative-deepening depth 2, which cannot see a 3-ply occupy-then-hold control win; use `--think-ms 400` (or higher) if you want the bot to convert those. `--search-profile enhanced` is the same tree with `eval_margin_scale=100`. Other personalities stay selectable via `--search-profile` / `--bot-config`.

```text
Usage: apa-kan [OPTIONS]
  --bot1 / --bot2 <human|random|greedy|minimax|minimax-legacy|mcts>
  --search-profile <exactplay|enhanced|classic|plain|tactical|positional|explorative|deep_mcts|counterplay>
  --bot-config <path.toml>                   Overlay a SearchConfig TOML
  --games-log <path|off> / --no-games-log    Per-game JSONL (on by default)
  --seed / --deck-seed <u64>
  --same-deck <on|off>                       Identical 27-tile start (default: on)
  --think-ms / --delay-ms <n>
  --cascade-winner-swap <on|off>             Ratchet reward (default: on)
  --ratchet-cascade <on|off>                 Cascade drops count as ratchets (default: on)
  --opening-double <on|off> / --opening <2-2-1-1|1-1-1-1>
  --objective <control|capture-score>        Win condition (default: control)
  --ruleset <control|capture-b|capture-e|capture-simple>
  --score-target <n> / --unlimited-spawn / --graveyard / --mark-capture-routing <off|b>
  --bench-color-ring-cap <n>                 0 = unlimited per color (default: 0)
  --no-immediate-return / --repetition-ends
  --cascade-turn-gain <on|off>               Extra-turn on cascade drop when the ratchet is off (default: on)
  --endgame-rule <control-cascade|low-value>
  --capture-mode <local-claim|cascade>
  --singles-swap <on|off|normal-only>
  --single-braids <on|off>
  --channel-mode <additive|independent-max|extremum>
  -h, --help
```

`apa-kan --help` lists generation knobs (ring weights, zags, beads, emblems, drift, deck size, tokens) and search overlays. Per-bot TOML profiles in [`apa-kan/game/bots/`](apa-kan/game/bots/) still load via `--bot-config` / `--search-profile`. Live default is [`exactplay`](apa-kan/game/bots/exactplay.toml).

Headless screenshot (Bevy window under xvfb, or the PNG renderer without `desktop`):

```bash
cargo run -p apa-kan -- --screenshot apa-kan/game/screenshots/board.png --width 1280 --height 800
```

Search head-to-head. Doubles allowed is the locked default. Default search profile is `exactplay`. Default work budget (`--budget nodes:132000,iters:2600`) keeps the same seed replayable.

```bash
cargo run -p apa-kan --bin apa-kan-bench --release --no-default-features -- --games 6
```

The locked-ruleset sanity cell (exactplay minimax mirror, light budget, zags on, zag-mismatch sum) lives in [`apa-kan/game/benchmark_results/opening_2211/`](apa-kan/game/benchmark_results/opening_2211/). Historical experiment logs: [`apa-kan/game/benchmark_results/archive/`](apa-kan/game/benchmark_results/archive/).

## Capturing game logs

Human-vs-bot (and bot-vs-bot) games in the playable app write a reconstructable JSONL log **by default**, the same schema `apa-kan-bench` uses. The path is printed to stdout when the game starts (`game log: ...`).

**Where the file goes**

1. `--games-log /path/to/game.jsonl` writes that file.
2. Else `APA_KAN_GAME_LOG=/path/to/game.jsonl` (or `APA_KAN_GAME_LOG=off` to disable).
3. Else `$APA_KAN_GAME_LOG_DIR/` if set.
4. Else `$XDG_DATA_HOME/apa-kan/logs/` (fallback `~/.local/share/apa-kan/logs/`, then `./apa-kan-logs/`).
5. Filename: `apa-kan-<unix>-seed<N>.jsonl`.

`--no-games-log` disables capture. Screenshots skip logging.

Each file is one JSONL record: seed, ruleset, bot names, search profile, think-ms, opening deal / 7+4 setup, and every action (including SWAP partners). Replay with the same engine:

```bash
# Search the position before action 17 of game 1
cargo run -p apa-kan --bin apa-kan-analyze --release --no-default-features -- \
  --log ~/.local/share/apa-kan/logs/apa-kan-….jsonl --action 17

# Same, but cap ID at depth 6 and use a 4× light budget
cargo run -p apa-kan --bin apa-kan-analyze --release --no-default-features -- \
  --log path.jsonl --turn 40 --depth 6 --budget nodes:132000,iters:2600

# Bench logs work too (.jsonl.gz)
cargo run -p apa-kan --bin apa-kan-analyze --release --no-default-features -- \
  --log apa-kan/game/benchmark_results/opening_2211/sanity_defaults.jsonl.gz \
  --game 1 --action 12
```

The tool prints the best move, score, completed ID depth, nodes, and principal variation. `--diagnose` measures branching and search depth from a log (default: the locked-ruleset 300-game JSONL). Measured numbers and ranked depth fixes: [`apa-kan/game/benchmark_results/search_depth/`](apa-kan/game/benchmark_results/search_depth/).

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
