# RULES — Pattern Maker playtest (#139)

OTB companion for the 8-config matrix. Live client defaults stay Capture E
from #119 until a later explicit switch. `--ruleset pattern-pairs` is the
#133 replacement terminal on the capture-simple draft/movement stack.

## Shared (every cell)

- Board: near-side rosette-8. P1 home diamond `{17,18,19,20}`, P2 `{5,6,7,8}`.
  Node 0 (center) is omitted **only** for pattern detection.
- Same mixed 27-tile collection (`--same-deck on`). P2 palette permutation is
  `--mirror-palette permute`, not a seat swap.
- Draft 7 secretly, reveal, +4 to a public bench of 11. Extremum channels,
  bench color-ring cap 5, Capture E routing, shared graveyard, RECOVER,
  CLAIM, surround flip, adjacent normal-single SWAP, team opening ADDs.
- No win by points, extraction, control, compulsory exit, or hard Must Add.
- Fallback endings: lockout, elimination, repetition, 200-turn cap.
- Light H2H: release, `--no-default-features`, exactplay minimax vs minimax.

## Two Pairs (`pairs`, `pairs_two`, `pairs_add`, `pairs_add_two`, `hold`, `double`)

Win: own **two disjoint consecutive pairs on one printed circle** (skip the
center). Equivalent printed instructions:

1. Four consecutive on one skip-0 6-cycle (**crescent**, 48 masks).
2. Two split pairs on one skip-0 6-cycle (**twins**, 24 masks).

Both sides completing on the same action is a **draw** (`simultaneous_pattern`).
A geometric hole is not always a legal winning action (suicide ADD, a MOVE
that vacates a required tile). Overlay: gold = winning tiles, grey = geometric
gap, green = legal finish.

Instant timing (default): resolve all effects of each action; a completed
mask wins immediately, including during two-phase preparation.

## Books (`book`, `challenger`) — after #134

`--ruleset pattern-book` replaces the fixed 72-mask set with the **union** of
three face-up cards. One completed card wins. Pieces may advance several
cards. Canonical sorted IDs; card order must not affect rules or search.

| ID | instruction | masks |
|---|---|---|
| crescent | Four consecutive on one printed circle, skipping the center | 48 |
| twins | Two split pairs on one printed circle, skipping the center | 24 |
| constellation | Every other node of any one of I, S or O (both parities) | 6 |
| crown | Three consecutive outer tips and the inner node under the middle one | 8 |
| wheel | Any four consecutive inner nodes, wrapping allowed | 8 |
| bridge | Corresponding inner and outer nodes of two opposite spokes | 4 |
| braid | Three consecutive positions and a spur on the crossing circle | 16 |

Default pack: `crescent,twins,constellation` (78 unique). Frozen challenger
from #135 PR #143: `bridge,constellation,wheel`.

## Finish modes (`#137`)

- **instant** — unchanged #133 (cells `pairs*`, `book`, `challenger`).
- **hold** — finish your turn showing a pattern and still own at least one of
  those same masks after the opponent's entire reply.
- **double** — own at least two distinct complete four-node masks at the same
  instant-timing snapshot. Report single-circle doubles separately from
  multi-circle doubles.

## Soft Must Add (`#138`)

`--must-add soft`: after the opening, if any **safe** ADD onto an empty own
home node exists (incoming tile survives), the mover must play one. Two-phase:
compulsory preparation then a required MOVE/SWAP unless terminal. A full
diamond, empty bench, or all-unsafe placements fall back to the unmodified
turn. No new lockout for a failed placement. No compulsory exit.

## Two-phase (`#128`)

`--turn-mode two-phase`: optional prep (ADD / CLAIM / RECOVER) then a required
MOVE/SWAP, or skip-prep MOVE/SWAP. One search budget per complete player turn.
A terminal prep (pattern win) skips main.

## Exact play commands

```
cargo run --release --no-default-features -p apa-kan -- --ruleset pattern-pairs
cargo run --release --no-default-features -p apa-kan -- --ruleset pattern-pairs --turn-mode two-phase
cargo run --release --no-default-features -p apa-kan -- --ruleset pattern-pairs --must-add soft
cargo run --release --no-default-features -p apa-kan -- --ruleset pattern-pairs --must-add soft --turn-mode two-phase
cargo run --release --no-default-features -p apa-kan -- --ruleset pattern-pairs --pattern-finish hold
cargo run --release --no-default-features -p apa-kan -- --ruleset pattern-pairs --pattern-finish double
cargo run --release --no-default-features -p apa-kan -- --ruleset pattern-book --pattern-book crescent,twins,constellation
cargo run --release --no-default-features -p apa-kan -- --ruleset pattern-book --pattern-book bridge,constellation,wheel
```

`--must-add`, `--pattern-finish`, and `--ruleset pattern-book` land with
`#138` / `#137` / `#134`. `--ruleset pattern-pairs` is playable on this stack.

Twin palette: append `--mirror-palette permute`.

## Seed blocks (bench)

`--games 75 --seed 300` with two `minimax:minimax` pairings:

| pairing | seeds |
|---|---|
| 0 | 300–374 |
| 1 | 10300–10374 |

Two seed blocks, not 75 seat swaps. Print:

```
target/release/apa-kan-h2h seeds --seed 300 --games 75 --pairings 2
```
