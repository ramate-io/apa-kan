# RESULTS — H2H simplified (#127) Stage 1

Do not retune rules in response to poor scores. Live defaults and
`capture-e` replay are unchanged. Nothing in this stack is merged to
`main`.

## SHAs and dependency order

`#132` (#125, `ebc89ed`) → `#140` (#126, `72ad412`) + `#136` (#127 runner,
`1a61cca`, regular-merged `--no-ff`) → this PR.

| pin | SHA |
|---|---|
| `STAGE1_ENGINE_SHA` | `8d679e3da8f633de42e5dcb2a46f771d54000b7a` |
| binary | `cargo build --release --no-default-features -p apa-kan --bin apa-kan-bench` (and `apa-kan-h2h`) from that SHA |

## Cell status (fan-out)

One cell is **~65 minutes** on this 4-CPU VM (`jobs=4`, light budget
`nodes:33000,iters:650`). That is far above the 8–10 minute threshold, so
this worker completed **legacy only** and is **not** running the rest here.

| cell | n | status |
|---|---|---|
| `legacy` | 150 | **done** — validate PASS, `stage1/legacy/` |
| `legacy_perm` | 0 | **fan-out** — `--ruleset capture-e --mirror-palette permute` |
| `edge` | 0 | **fan-out** — `--ruleset capture-e --channel-mode extremum` |
| `edge_perm` | 0 | **fan-out** |
| `deck` | 0 | **fan-out** — `--ruleset capture-e --bench-color-ring-cap 5 --bench-ring-cap 17` |
| `deck_perm` | 0 | **fan-out** |
| `simple` | 0 | **fan-out** — `--ruleset capture-simple` |
| `simple_perm` | 0 | **fan-out** |

Independent workers: unique `H2H_DIR` (or `--cells NAME` into this tree),
`H2H_REUSE_BIN=1` after a binary built at `STAGE1_ENGINE_SHA`,
`H2H_JOBS=4 H2H_CPU_BUDGET=4`.

```
H2H_REUSE_BIN=1 H2H_JOBS=4 H2H_CPU_BUDGET=4 \
  apa-kan/game/benchmark_results/h2h_simplified/run_stage1.sh --cells legacy_perm
```

Repeat for `edge`, `edge_perm`, `deck`, `deck_perm`, `simple`, `simple_perm`.

## `legacy` (Capture E, unchanged #119)

Timed **3868 s (~64.5 min)** wall, `--jobs 4`, `--measure-games 0`.
`apa-kan-h2h validate`: `n=150/150 unique_seeds=150 missing=0 extra=0 dup=0
schema=0 replay=0 PASS`. Seeds **300–374 and 10300–10374**. Replay agreed
on final state, end reason, removals, collections/picks. No `search_ms` in
JSONL. `run_meta.txt` `git_sha=8d679e3da8f633de42e5dcb2a46f771d54000b7a`.

Collection fingerprints: 150 unique P1, 150 unique P2 (same-deck, no
permute). Cross-treatment checks (`legacy == edge`, `deck == simple`, P1
base == perm) **cannot run until those cells exist**.

| metric | value | denom |
|---|---|---|
| P1 W-D-L | **66-7-77** | 150 games |
| objective (score) | 81 | games |
| lockout | 47 | games |
| elimination | 0 | games |
| repetition | 2 | games |
| turn limit | 20 | games |
| median / p90 turns | 99.0 / 200.0 | completed player turns |
| mean turns | 113.13 | games |
| ended ≤12 / ≤20 | 1 / 1 | games |
| actions per turn | 1.007 | completed player turns |
| quiet turns / total turns | 16112 / 16970 | completed player turns (0 enemy removals) |
| longest quiet run (mean) | 47.97 | max consecutive quiet turns / game |
| enemy / self removals per game | 6.38 / 7.95 | tiles |
| mutual trades | 787 | actions with enemy≥1 and self≥1 |
| clean vs mutual capture | 152 / 787 | capturing actions |
| repeated SWAP pairs | 530 | unordered tile-id pairs SWAP ≥2×, summed |
| RECOVER per game | 6.37 | games |
| center occupancy (end) | 0.540 | games × 1 center |
| diamond occupancy (end) | 0.352 | games × 8 diamond nodes |
| pick failures / resamples / repairs / extend repairs | 0 / 0 / 0 / 0 | games (`SetupLog.draft`) |
| color / ring / type cap skips | 0 / 0 / 200 | games |
| cap saturation / color_tight / ring_tight | 264 / 0 / 264 | 300 benches |
| singles / doubles / triples / colors | 6.49 / 3.25 / 1.26 / 2.85 | per bench |
| score ties (non-win, equal captures) | 7 | games |
| positive ties (`tie_freq`) | 37380 | directed scoring contacts (read-only) |
| neutral edges | 37412 | same; 32 of these are 0–0 not positive ties |
| dropped support | 1772 | MOVE origins, additive match & extremum drop |
| search nodes_sum / truncated / fallback | 559422547 / 16935 / 0 | completed search plies |
| mm depth mean | 4.74 | completed search plies |

Self-captures outnumber enemy removals (7.95 vs 6.38). Mutual trades
dominate capturing actions (787 vs 152 clean). Quiet turns are 95% of
completed player turns. p90 turns is the 200-turn cap. This is a **slow,
trade-heavy Capture E** under exactplay — reported, not retuned.

Draft: 0 pick failures, 0 collection resamples/repairs. Ring cap is
saturated on 264/300 benches (`ring_tight`); type-cap skips 200 over the
cell (zag/braid/bead 6 during generation). Color cap is off, so
`color_cap_skips=0` and `color_tight=0` as expected.

Edge telemetry is the counterfactual on additive Capture E (read-only
extremum resolution of raw channels). Almost every recorded (0,0)
contact is a **positive tie** (37380/37412). Dropped support 1772 is the
count of friendly neighbors that additive would credit and extremum
would not.

## Qualitative traces (replayable)

1. **Short lockout — seed 10317, t12.** P2 wins `locked_out` in 12 turns
   (the only ≤12 game). Opening six ADDs, P1 self-captures on t5 ADD to
   17, then RECOVER / ADD while P2 MOVEs 8→15 (mutual capture t10) and
   5→2. Replay: same JSONL, `apa-kan-h2h validate` already covered this
   seed.

2. **Repetitive exchange — seed 325, t181.** Draw `repetition`, 4–4. Last
   six plies are quiet MOVEs around the center/home (17→0→20→15 vs
   4→10→8→5). Also seed **328, t160**: P2 wins on `repetition` 2–4 after
   a similar MOVE loop through the center.

3. **Stall / degenerate quiet — seed 10312, t200.** P2 wins on
   `turn_limit` (P1 score 0, P2 score 1). Longest quiet run in the cell
   (**194** consecutive player turns without an enemy removal). Late
   plies are SWAP/MOVE with 14–16 positive ties on the board and
   `dropped_support` 0–1. 47 SWAPs in 200 turns.

4. **Repeated SWAP — seed 322, t156.** P1 wins on score 5–1. One
   unordered SWAP pair repeats **12** times (cell max). 108 MOVEs, 27
   SWAPs.

5. **Opening reference — seed 300, t86.** P2 lockout, 3–4. Typical
   mixed Capture E: 22 ADD, 40 MOVE, 16 SWAP, 8 RECOVER. Both benches
   `ring_sum=17` / `ring_tight`.

## Cross-treatment fingerprints (deferred)

| check | status |
|---|---|
| `legacy` P1 == `edge` P1 | needs `edge` |
| `legacy` P1 == `legacy_perm` P1 | needs `legacy_perm` |
| `legacy` P2 == `legacy_perm` P2 | expect **drift** (palette permute) |
| `deck` == `simple` | needs both |
| `deck`/`simple` vs `legacy`/`edge` | expect **drift** (color-cap zeros sampling) |

## Smoke (engine SHA, `--games 2`, all 8 cells)

All 8 cells ran with `--games 2` (4 games = seeds 300, 301, 10300, 10301).
Every gzip JSONL `apa-kan-h2h validate` **PASS**. `--jobs 1` vs `--jobs 4`
on `simple`: JSONL byte-identical (`sha256 59b3cf07…`), no `search_ms`.

## Issues

- No correctness, draft-feasibility, or replay failures on `legacy`.
- Wall time (~65 min/cell) blocks a single-VM 8-cell matrix. Fan-out the
  seven remaining cells; do not shrink budgets or retune rules.
- `ai::tests::minimax_takes_immediate_petal_majority_win` is an 80 ms
  wall-clock search test that flaked once under a full `--lib` load and
  passed in isolation; unrelated to Stage 1 scoring.
