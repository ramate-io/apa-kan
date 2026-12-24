# H2H simplified (#127)

Reproducible runner, compressed JSONL, engine replay, and diagnostics for
the Capture E simplification stack and the later objective × turn-mode
matrix. This directory does **not** change live defaults and does **not**
implement #125–#126 or #128–#131.

## Light package (both stages)

Build a fresh pinned binary. Do not reuse a stale `target/` unless
`H2H_REUSE_BIN=1` is set on purpose.

```
cargo build --release --no-default-features -p apa-kan --bin apa-kan-bench
cargo build --release --no-default-features -p apa-kan --bin apa-kan-h2h
```

Common CLI (preset next, then its overrides, then `--mirror-palette permute`
only on the twin):

```
--pairings minimax:minimax,minimax:minimax
--games 75 --seed 300 --same-deck on --pick search
--search-profile exactplay --zags on --zag-mismatch sum
--budget nodes:33000,iters:650 --no-depth-probe --jobs 4
```

No inherited `--endgame-rule`, cascade, or ratchet overrides. The bench
binary already defaults those from the chosen `--ruleset`.

## Seed schedule

`apa-kan-bench` offsets pairing index `p` by `p * 10_000` (see
`game/src/bin/bench.rs`). With `--games 75 --seed 300` and two
`minimax:minimax` pairings each cell uses:

| pairing | seeds |
|---|---|
| 0 | 300–374 |
| 1 | 10300–10374 |

These are **two seed blocks, not 75 verified seat swaps**. 150 unique
seeds per cell. Preserve the same lists across cells. Use paired claims
only where collections, picks, and seats actually match.

Print them:

```
target/release/apa-kan-h2h seeds --seed 300 --games 75 --pairings 2
```

## CPU budget

| env | meaning | default |
|---|---|---|
| `H2H_JOBS` | `--jobs` inside one cell (independent games) | 4 |
| `H2H_CPU_BUDGET` | cap for this worker | `nproc` |
| `H2H_GAMES` | games per pairing (75 → 150/cell) | 75 |
| `H2H_DRY_RUN` | print commands only | 0 |
| `H2H_REUSE_BIN` | skip the fresh release build | 0 |

Each search stays single-threaded. Split cells across workers with unique
`--cells` and a shared `H2H_CPU_BUDGET` so `--jobs` sums stay at or under
the machine. Independent output directories: `stage1/<cell>/` and
`stage3/<cell>/`.

## Stage 1 — 1,200 games on the #125+#126+#136 stack

This integration PR wires the runner onto #140 and runs Stage 1. Smoke:

```
apa-kan/game/benchmark_results/h2h_simplified/run_stage1.sh smoke
```

Full matrix (150 games × 8 cells):

```
apa-kan/game/benchmark_results/h2h_simplified/run_stage1.sh --cells all
```

One worker, one cell:

```
H2H_JOBS=4 H2H_CPU_BUDGET=4 \
  apa-kan/game/benchmark_results/h2h_simplified/run_stage1.sh --cells legacy
```

| cell | CLI after common options |
|---|---|
| `legacy` | `--ruleset capture-e` |
| `legacy_perm` | `--ruleset capture-e --mirror-palette permute` |
| `edge` | `--ruleset capture-e --channel-mode extremum` |
| `edge_perm` | same + permute |
| `deck` | `--ruleset capture-e --bench-color-ring-cap 5 --bench-ring-cap 17` |
| `deck_perm` | same + permute |
| `simple` | `--ruleset capture-simple` |
| `simple_perm` | `--ruleset capture-simple --mirror-palette permute` |

On current `main` (Capture E from #119) only `legacy` / `legacy_perm`
exist. `edge` needs #125; `deck` / `simple` need #126. The runner fails
loudly on missing flags rather than retuning.

Smoke on `main` (4 games: 2 pairings × 2 deals, base + perm):

```
apa-kan/game/benchmark_results/h2h_simplified/run_stage1.sh smoke
```

## Stage 3 — after #128–#131 on the verified Stage 1 SHA

```
apa-kan/game/benchmark_results/h2h_simplified/run_stage3.sh --cells all \
  --reuse-stage1-simple apa-kan/game/benchmark_results/h2h_simplified/stage1
```

Sixteen cells: `{capture-simple,extinction,clean-capture,clean-breakthrough}`
× `{single,two-phase}` × `{base,perm}`. `--turn-mode` is #128.
Reuse of Stage 1 `simple` / `simple_perm` runs `apa-kan-h2h reuse-check`
first (rules, deals, exactplay, light budget, seed list, sampled
action-for-action replay). Copy only on PASS; otherwise rerun and explain.

## Replay, summary, compare

Per cell the runner writes `games.jsonl.gz`, `summary.txt`, `record.txt`,
`run_meta.txt`, then:

```
target/release/apa-kan-h2h validate --log stage1/legacy/games.jsonl.gz \
  --cell legacy --games 75 --seed 300 --pairings 2 --out stage1/legacy/validate.txt
target/release/apa-kan-h2h summary --log stage1/legacy/games.jsonl.gz \
  --cell legacy --out stage1/legacy/metrics.txt
target/release/apa-kan-h2h compare --dir stage1 --out stage1/COMPARE.txt
target/release/apa-kan-h2h fingerprints --log A.jsonl.gz --against B.jsonl.gz
```

Gzip is the on-disk format (`flate2`, works with `--no-default-features`).
JSONL fields are defined in `apa-kan-core::bench_log`. New optional fields
(flips, search nodes/truncation/fallback, collection fingerprints, draft
shares, phase / clean / extinction hooks) decode as absent on older logs.

## Denominators

Every metric line in `apa-kan-h2h summary` names its denominator:

- **P1 W-D-L, end-reason breakdown, ended by turn 12/20**: games in the cell (`n`, 150 on a full cell).
- **median / p90 turns**: completed player turns per game.
- **actions per turn**: actions / completed player turns. Quiet turns (no enemy removal) are counted separately, not as “no action”.
- **enemy / self removals per game**: tiles, not actions.
- **mutual trade**: one action with ≥1 enemy and ≥1 self removal.
- **clean vs mutual capture rates**: actions that captured, split clean (enemy≥1, self=0) vs mutual.
- **repeated SWAP pairs**: unordered tile-id pairs that SWAP at least twice in a game, summed over games.
- **longest quiet run**: max consecutive completed player turns with 0 enemy removals.
- **center / diamond occupancy**: final position; center is node 0; diamonds are the near-side rosette sets P1 `{17,18,19,20}` and P2 `{5,6,7,8}` (8 slots × games).
- **draft shares**: per bench (2 per game), from `SetupLog.draft` (`DraftDiagnostics`) when present, else `GameLog.draft` bench shares. Never both. Cap saturation is benches sitting on a live color or ring cap.
- **ties**: games that are not a win and have equal capture scores.
- **positive ties (`tie_freq`) / neutral edges / dropped support**: read-only from the post-action board (MOVE origin for dropped support). Does not change scoring, legality, or hashes.
- **search truncated / fallback**: completed search plies (unknown ≠ zugzwang). Wall-clock `search_ms` is **not** written to JSONL (`--jobs 1` vs `--jobs 4` must match). Exact CLI lives in `run_meta.txt` and the text summary `# argv` line.

Stage 3 hooks (extinction, clean, two-phase, threat/zugzwang) print
`present=false` on Stage 1 logs. A forced move is never zugzwang.
Incomplete searches are `unknown`.

## Local play (rulesets as they land)

```
cargo run --release --no-default-features -p apa-kan -- --ruleset capture-e
cargo run --release --no-default-features -p apa-kan -- --ruleset capture-e --channel-mode extremum
cargo run --release --no-default-features -p apa-kan -- --ruleset capture-e --bench-color-ring-cap 5 --bench-ring-cap 17
cargo run --release --no-default-features -p apa-kan -- --ruleset capture-simple
cargo run --release --no-default-features -p apa-kan -- --ruleset capture-simple --turn-mode two-phase
cargo run --release --no-default-features -p apa-kan -- --ruleset extinction --turn-mode single
cargo run --release --no-default-features -p apa-kan -- --ruleset clean-capture --turn-mode single
cargo run --release --no-default-features -p apa-kan -- --ruleset clean-breakthrough --turn-mode single
```

`--channel-mode extremum`, `--bench-color-ring-cap`, `capture-simple`,
`--turn-mode`, `--ruleset extinction`, and `--ruleset clean-capture` are
wired on this integration stack. `--ruleset clean-breakthrough` belongs
to #131. Live defaults and `capture-e` replay stay unchanged.

## CI

`apa-kan-core` unit tests cover seed blocks, schema, summary arithmetic,
and a 1–2 seed greedy replay round-trip. Full 1,200-game runs stay out of
CI. Do not commit smoke `stage1/` output.
