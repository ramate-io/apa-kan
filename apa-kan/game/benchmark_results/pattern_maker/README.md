# Pattern Maker H2H (#139)

Runner, frozen catalog manifest, replay validation, and diagnostics for the
Pattern Maker comparative matrix. **Does not change live defaults.** Does not
run the 2,400-game matrix from this PR. `#134`, `#137`, and `#138` land in
parallel; this directory is the reusable orchestration so the integrated pin
can smoke and then execute the exact 16 × 150 matrix with zero friction.

Reuse `#136` / `#142` light package, seed schedule, and `apa-kan-h2h`. Stage 1
outputs under `h2h_simplified/` are not modified.

## Light package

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

## Frozen challenger (#135 PR #143)

```
--ruleset pattern-book --turn-mode single --pattern-book bridge,constellation,wheel
```

Canonical sorted IDs: `bridge,constellation,wheel` (catalog `pattern-book-134-v1`).
Selected on Stage 1 `simple` seeds **300–374** only. Held-out **10300–10374**
must be scored separately. No Pattern Maker H2H was inspected for the freeze.
No random draw inside this cell.

## 16 cells (8 configs × 2 palettes × 150 games = 2,400)

See `MANIFEST.json`. Unspecified finish is instant; unspecified Must Add is off.

| cell | CLI after common options |
|---|---|
| `pairs` | `--ruleset pattern-pairs --turn-mode single` |
| `pairs_two` | `--ruleset pattern-pairs --turn-mode two-phase` |
| `pairs_add` | `--ruleset pattern-pairs --turn-mode single --must-add soft` |
| `pairs_add_two` | `--ruleset pattern-pairs --turn-mode two-phase --must-add soft` |
| `hold` | `--ruleset pattern-pairs --turn-mode single --pattern-finish hold` |
| `double` | `--ruleset pattern-pairs --turn-mode single --pattern-finish double` |
| `book` | `--ruleset pattern-book --turn-mode single --pattern-book crescent,twins,constellation` |
| `challenger` | `--ruleset pattern-book --turn-mode single --pattern-book bridge,constellation,wheel` |

Each row has a `_perm` twin that appends `--mirror-palette permute`. Independent
output directory per cell: `cells/<cell>/`.

On this `#133` stack only `pairs` / `pairs_two` (and their perm twins) exist.
`--must-add`, `--pattern-finish`, and `--ruleset pattern-book` fail loudly
until `#138` / `#137` / `#134` land. Do not retune.

## Smoke vs full matrix

```
# This PR / CI-shaped check: pairs + pairs_two, --games 2 (4 games × 2 cells)
apa-kan/game/benchmark_results/pattern_maker/run_pattern_maker.sh smoke

# After #134+#137+#138 on one pin: smoke every cell
apa-kan/game/benchmark_results/pattern_maker/run_pattern_maker.sh smoke-all

# Full 2,400 games — NOT in this PR
apa-kan/game/benchmark_results/pattern_maker/run_pattern_maker.sh --cells all

# One worker, one cell
H2H_JOBS=4 H2H_CPU_BUDGET=4 \
  apa-kan/game/benchmark_results/pattern_maker/run_pattern_maker.sh --cells pairs
```

Suggested full-matrix split (one CPU budget, independent workers):

1. `pairs,pairs_perm,pairs_two,pairs_two_perm,pairs_add,pairs_add_perm,pairs_add_two,pairs_add_two_perm`
2. `hold,hold_perm,double,double_perm,book,book_perm,challenger,challenger_perm`

## Diagnostics

Per cell the runner writes `games.jsonl.gz`, then:

```
target/release/apa-kan-h2h validate --log cells/pairs/games.jsonl.gz \
  --cell pairs --games 75 --seed 300 --pairings 2 --out cells/pairs/validate.txt
target/release/apa-kan-h2h summary --log cells/pairs/games.jsonl.gz \
  --cell pairs --out cells/pairs/metrics.txt
target/release/apa-kan-h2h summary --log cells/pairs/games.jsonl.gz \
  --cell pairs --block 0 --out cells/pairs/block_300.txt
target/release/apa-kan-h2h summary --log cells/pairs/games.jsonl.gz \
  --cell pairs --block 1 --out cells/pairs/block_10300.txt
target/release/apa-kan-h2h pattern --log cells/pairs/games.jsonl.gz \
  --cell pairs --out cells/pairs/pattern.txt
target/release/apa-kan-h2h forks --log cells/pairs/games.jsonl.gz \
  --cell pairs --per-block 5 --out cells/pairs/forks.txt
target/release/apa-kan-h2h compare --dir cells --out COMPARE.txt
```

`validate` replays every game and checks final board, **per-seat ownership**,
graveyard (when logged), objective masks, phase, and end reason.
`pattern` reconstructs fortress / quiet-vs-threat / Soft Must Add counters
when `#137`/`#138` fields are absent. `forks` classifies the first threat on
the first five seeds of each block.

Optional JSONL fields: `SCHEMA.md`.

## CPU budget

Same env as Stage 1: `H2H_JOBS`, `H2H_CPU_BUDGET`, `H2H_GAMES`, `H2H_DRY_RUN`,
`H2H_REUSE_BIN`. Each search stays single-threaded.

## CI

`apa-kan-core` unit tests cover optional-field decode, pattern-pairs replay,
Stage 1 gzip backward compatibility (first two games of `simple` if present),
and the two-way fork classifier. Full 2,400-game runs stay out of CI.
Do not commit smoke `cells/` output.
