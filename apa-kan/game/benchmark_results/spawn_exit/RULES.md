# Spawn-exit (V3 / V4 / V5) and extraction

Stacked on `--ruleset capture` (capture-e). The goal is to discourage
fortress-building on the team spawn diamonds and push tiles forward.

Spawn-exit is one config (`--spawn-exit`) plus an optional no-return flag
(`--spawn-no-return`). Named presets compose the capture-e bundle with those
toggles. Later flags still override.

| preset | `--spawn-exit` | `--spawn-no-return` |
|---|---|---|
| `capture` / `capture-e` (baseline) | `off` | `off` |
| `capture-v3` / `capture-exit-if-possible` | `exit-if-possible` | `off` |
| `capture-v4` / `capture-exit-or-graveyard` | `exit-or-graveyard` | `off` |
| `capture-v5` / `capture-exit-no-return` | `exit-or-graveyard` | `on` |

Play:

```
cargo run --release --no-default-features -p apa-kan -- --ruleset capture
cargo run --release --no-default-features -p apa-kan -- --ruleset capture-v3
cargo run --release --no-default-features -p apa-kan -- --ruleset capture-v4
cargo run --release --no-default-features -p apa-kan -- --ruleset capture-v5
```

Equivalent flags on capture-e: `--spawn-exit exit-if-possible`,
`--spawn-exit exit-or-graveyard`, and `--spawn-exit exit-or-graveyard
--spawn-no-return on`.

## Spawn zone

The zone is the same set a player may ADD onto: under team spawn, that is
their diamond (`Board::team_spawns`). Default (near-side) diamonds:

| team | inner | spawn-ring | outer tip |
|---|---|---|---|
| P1 (−Y, by P1's bench) | 18 | 17, 20 | 19 |
| P2 (+Y, by P2's bench) | 6 | 5, 8 | 7 |

An opponent sitting on your diamond does **not** bind you. Only your own
tiles on your own zone count. Opening ADDs (`team_opening_adds`, default 3)
override spawn-exit: plies 1–6 stay forced ADDs.

## What counts as leaving

A MOVE or SWAP **exits** when at least one of the mover's tiles leaves the
zone. Intra-zone shuffles (17→18, 18→19, …) are not exits.

- **MOVE** from a node you occupy on your zone to a node off the zone.
- **SWAP** counts if a mover-owned spawn tile swaps with a node off the zone
  (initiator or partner). Two of your tiles swapping inside the zone do not
  count. Swapping your spawn tile with an enemy tile off-zone does count.
- ADD, CLAIM, RECOVER, CONVERT, Pass, and EVACUATE are never exits.

With several of your tiles on the zone, any legal exit of *any* of them
satisfies the rule for that turn. You are not required to empty the zone
in one action.

## V3 `exit-if-possible`

On a turn where you occupy your zone (after the opening ADDs): if any legal
MOVE or SWAP is an exit, you must play one of those. Otherwise play
normally (ADD, CLAIM, RECOVER, intra-zone MOVE, …).

A stuck triple that cannot gather matched-neighborhood support can stay and
you may ADD more onto the diamond. That is the weak lever.

## V4 `exit-or-graveyard`

Same force as V3 when an exit exists. If none is legal, the only legal
action is **EVACUATE**: send one stuck spawn tile to the graveyard.

**Which tile.** The mover's spawn-zone tile on the **lowest node id**.
Example: tiles on 17 and 20 with no legal exit → evacuate 17; 20 stays and
will bind next turn if it still cannot leave.

**What EVACUATE is not.** It is not a capture: no points, no overwhelm
sweep, no surround-flip, no score. The tile is pushed onto the shared
graveyard (capture-e / e-routing pile). Either player may later RECOVER it
(oldest-first, taker owns it), same as any other shared-pile tile. The
action consumes the whole turn.

Search sees EVACUATE as a legal action, so a V4 lockout is not scored as
`LockedOut`.

## V5 = V4 + no returns

V4, plus tiles may never **MOVE or SWAP onto their owner's spawn zone**.
The ban is by the *tile's* owner, not the side to move: you cannot SWAP an
enemy tile onto *their* diamond either.

ADD onto your own zone stays legal (when spawn-exit is not forcing an exit
or evacuate). FLIP/CONVERT can still put a tile onto a spawn by changing
owner; the new owner is bound on their next turn.

## Edge cases

- **ADD onto spawns.** Never an exit. Under V3, legal only when no exit
  MOVE/SWAP exists (or you have no tile on the zone). Under V4/V5, if you
  occupy the zone and cannot exit, you evacuate instead of adding. After a
  full evacuate, the next turn with an empty zone may ADD onto it again.
- **Surround flip onto spawn.** A flip is not a MOVE. The new owner is
  bound next turn.
- **No-return-turns (2-ply).** Stacks with V5's permanent spawn ban. A tile
  that just left a spawn node also cannot step back onto that *node* for
  two plies even under V3/V4.
- **Matched-neighborhood (L1).** A double/triple with too few matched
  neighbors cannot MOVE off. That is the usual V4 evacuate trigger.
- **SWAP-only exits.** A 1-ring on spawn next to an off-zone tile may be
  forced to SWAP rather than ADD.
- **Pass / locked out.** If V4 would evacuate, that counts as a legal
  action, so `no_moves_loses` does not fire.

Bots are unchanged: exactplay search/eval, no spawn-exit tactics or
playstyle hints.

## Extraction (`--ruleset capture-extract`, `--extraction-win on`)

Keeps the capture-e rules **and** spawn-exit V3 (exit-if-possible; the
phase-1 pick: shortest games, most score finishes, fewer turn-limit
stalls than V4/V5), and adds an immediate win: get any
one of your tiles onto the **antipodal outer tip** — the outermost node of
the opponent's diamond (P1 → 7, P2 → 19 on the default board). Capture-score
still wins at the target. Both occupying after the same action is a draw.

Occupy is occupy: MOVE, SWAP, or a surround-flip that grants ownership
all count. You cannot ADD onto the opponent's diamond, so ADD never
extracts. Sitting on your own outer tip is sitting on the opponent's
crown-square; they can SWAP onto it and win.

Eval scores this as a win-condition term only: occupying is already
terminal (`WIN − ply`); a vacant tip with your tile on a graph neighbor
is a one-move threat (`WIN/8`, opponent `WIN/6`), the same budget as the
center-rush neighbor check. No pathfinding or "run to the tip" hints.

Play: `cargo run --release --no-default-features -p apa-kan -- --ruleset capture-extract`

Light H2H (see `RESULTS.md`): 120/150 mixed games extract (median 28.5
plies, 0 turn-limits); the color-permuted twin is 61 extract / 63 score
/ 26 lock (median 44).

## Extraction counts (`--extract-target`, `--extract-streak`, `--extract-step-on`)

Same V3 spawn-exit and diamond as capture-extract. Score and turn-limit
still end the game when extraction does not.

**Removal.** In count and streak modes, a scored extraction takes that
tile off the board permanently: not the graveyard, not the bench, not
recoverable, not a capture (no points). First-occupy capture-extract
does not remove (the game is already over).

**Step-on.** `--extract-step-on`: an extraction counts only when the
action is `MOVE { from, to }` with `to` = the actor's antipodal tip and
`from` a **graph neighbor** of `to` (`Board::neighbors`, occupancy
adjacency — unique nodes sharing a generating-circle arc). After
captures and surround-flips the actor's own tile must still occupy the
tip.

These do **not** score a step-on extraction:

- a MOVE that hops onto the tip from a non-neighbor (legal hop
  destinations via empty intermediates)
- SWAP landing on the tip, even from a neighbor
- ADD (illegal onto the opponent diamond anyway)
- CONVERT or a surround-flip that grants ownership of a tile already
  on the tip
- sitting on the tip from a previous non-scoring arrival; leave and
  step back from a neighbor

Without step-on, any occupy after the action counts (MOVE hop, SWAP,
flip, CONVERT), matching capture-extract.

**Count.** `--extract-target N` (N≥2): first to N scored extractions
wins. Named: `capture-extract-n2`, `-n3`, `-n4` (all step-on).

**Streak.** `--extract-streak`: two scored extractions in a row, with
no opponent extraction in between. An opponent extract resets your
streak to 0 and starts theirs at 1. Simultaneous both-extract (rare)
clears both streaks. Named: `capture-extract-streak` (any occupy) and
`capture-extract-streak-stepon`.

Play:

```
cargo run --release --no-default-features -p apa-kan -- --ruleset capture-extract-n2
cargo run --release --no-default-features -p apa-kan -- --ruleset capture-extract-n3
cargo run --release --no-default-features -p apa-kan -- --ruleset capture-extract-n4
cargo run --release --no-default-features -p apa-kan -- --ruleset capture-extract-streak
cargo run --release --no-default-features -p apa-kan -- --ruleset capture-extract-streak-stepon
```

## Color-diversity bench (`--bench-color-ring-cap`, `--bench-cost-cap`)

Same 7+4 pick as `--bench-ring-cap`, plus two optional caps. Failing either
makes the bench illegal. `RING_TYPE_CAP` (6 per non-normal ring type) is
unchanged. Capture-c still uses `--bench-ring-cap 17` (raw rings, emblems
ignored). The color-diversity experiment turns that off and uses:

- **`--bench-color-ring-cap 5`.** At most 5 rings of any one color on the
  11-tile bench (7-pick and +4). Counted by ring slots, same as type caps.
  Emblem cost does **not** count toward any color.
- **`--bench-cost-cap 22`.** Sum of `Tile::cost` ≤ 22. Cost is
  `n_rings + emblem.cost()` floored at 0: Crescent/Zs/Blocker +1, Rosette −1,
  none 0. This is the difference from `within_ring_cap`, which summed only
  `n_rings` against 17.

Completability, greedy/heuristic/search pick, and last-resort reserve
swaps all see both caps. Collection sampling turns off color-drift when
the color cap is on (default drift 160 otherwise collapses a 27-tile
collection onto one color, so a legal 11-subset cannot exist). Play:

```
cargo run --release --no-default-features -p apa-kan -- --ruleset capture-extract-streak
cargo run --release --no-default-features -p apa-kan -- --ruleset capture-extract-streak --bench-ring-cap 0 --bench-color-ring-cap 5 --bench-cost-cap 22
cargo run --release --no-default-features -p apa-kan -- --ruleset capture-extract-streak --bench-ring-cap 0 --bench-color-ring-cap 5 --bench-cost-cap 22 --score-target 0
```

`--score-target 0` (alias `--score-win off`) disables the first-to-N capture
win. Captures still remove tiles and still decide the turn-limit /
repetition fallback. Extraction streak is then the only objective win.
