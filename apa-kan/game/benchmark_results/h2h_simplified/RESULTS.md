# RESULTS — H2H simplified (#127) Stage 1 (complete)

Do not retune rules in response to poor scores. Live defaults and
`capture-e` replay are unchanged. Nothing in this stack is merged to
`main`. This PR does not implement #128 (two-phase), #129–#131
(objectives), or #133–#139 (Pattern Maker).

## SHAs and dependency order

`#132` (#125, `ebc89ed`) → `#140` (#126, `72ad412`) + `#136` (#127 runner,
`1a61cca`, regular-merged `--no-ff`) → **#142** (this PR).

| pin | SHA |
|---|---|
| `STAGE1_ENGINE_SHA` | `8d679e3da8f633de42e5dcb2a46f771d54000b7a` |
| binary | `cargo build --release --no-default-features -p apa-kan --bin apa-kan-bench` (and `apa-kan-h2h`) from that SHA |

All eight cells were produced from that frozen engine SHA (`run_meta.txt`
`git_sha=8d679e3da8f633de42e5dcb2a46f771d54000b7a`). Cell logs were
regular-merged (`git merge --no-ff`) from the fan-out branches; no engine
or runner edits, no rebase, no force-push, no GitHub merge of stacked PRs.

## Validation matrix (1,200 / 1,200 PASS)

Seeds **300–374 and 10300–10374** (two pairing-index × 10_000 blocks, not
seat swaps). Replay agreed on final state, end reason, removals, and
collections/picks. No `search_ms` in JSONL.

| cell | validate | unique seeds | replay |
|---|---|---|---|
| `legacy` | n=150/150 PASS | 150 | 0 mismatches |
| `legacy_perm` | n=150/150 PASS | 150 | 0 |
| `edge` | n=150/150 PASS | 150 | 0 |
| `edge_perm` | n=150/150 PASS | 150 | 0 |
| `deck` | n=150/150 PASS | 150 | 0 |
| `deck_perm` | n=150/150 PASS | 150 | 0 |
| `simple` | n=150/150 PASS | 150 | 0 |
| `simple_perm` | n=150/150 PASS | 150 | 0 |
| **total** | **1,200 / 1,200 PASS** | **1,200 unique (150×8)** | **0** |

Draft: **0 pick failures / resamples / repairs / extend repairs** on every
cell. Color-capped cells (`deck`/`simple` twins) show `color_cap_skips`
905–926 and `color_tight` 296–298 / 300 benches; uncapped cells have
`color_cap_skips=0` and `color_tight=0` as expected.

## Cross-cell fingerprints (PASS, no surprises)

Tool: `apa-kan-h2h fingerprints` on `games.jsonl.gz`. Exact P2 check:
`permute_palette` (Green→Blue→Orange→Green, LavenderPink↔Teal, Maroon
fixed) applied to `setup.p2_deck` ring colors, seed-aligned, 150/150.
Details in `stage1/FINGERPRINTS.txt`.

| check | result |
|---|---|
| `legacy` P1 == `edge` P1 | **PASS** shared=150 drift=0 |
| `legacy` P2 == `edge` P2 | **PASS** shared=150 drift=0 |
| `deck` P1 == `simple` P1 | **PASS** shared=150 drift=0 |
| `deck` P2 == `simple` P2 | **PASS** shared=150 drift=0 |
| P1 `legacy` == P1 `legacy_perm` | **PASS** shared=150 drift=0 |
| P1 `edge` == P1 `edge_perm` | **PASS** shared=150 drift=0 |
| P1 `deck` == P1 `deck_perm` | **PASS** shared=150 drift=0 |
| P1 `simple` == P1 `simple_perm` | **PASS** shared=150 drift=0 |
| P2 base vs P2 perm (all four twins) | **PASS** shared=0 drift=300; **exact `permute_palette` 150/150** |
| `deck`/`simple` vs `legacy`/`edge` | **PASS** shared_p1=0 drift_p1=300 shared_p2=0 drift_p2=300 (color-cap zeros, by design) |

Same deals do **not** imply same play: `deck` is additive + color-cap;
`simple` is extremum + color-cap. W-D-L therefore differs on identical
fingerprints.

## Comparison table (n=150 each)

Raw dump: `stage1/COMPARE.txt` (`apa-kan-h2h compare --dir stage1`).
Order below is treatment order, not the tool's alphabetical dump.

| cell | P1 W-D-L | obj | lock | elim | rep | lim | med | p90 | ≤12 | ≤20 | enemy/g | self/g | quiet_max |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| `legacy` | 66-7-77 | 81 | 47 | 0 | 2 | 20 | 99.0 | 200.0 | 1 | 1 | 6.38 | 7.95 | 48.0 |
| `legacy_perm` | 87-2-61 | 120 | 25 | 0 | 0 | 5 | 66.0 | 147.0 | 1 | 2 | 7.39 | 9.10 | 31.8 |
| `edge` | 70-12-68 | 21 | 87 | **1** | 0 | **41** | 120.0 | 200.0 | 3 | 5 | 3.68 | 4.53 | **75.0** |
| `edge_perm` | 69-3-78 | 51 | 89 | 0 | 0 | 10 | 76.0 | 164.0 | 0 | 2 | 5.63 | 6.71 | 37.9 |
| `deck` | **51-5-94** | 109 | 33 | 0 | 1 | 7 | 75.0 | 151.0 | 0 | 2 | 7.40 | 9.79 | 33.7 |
| `deck_perm` | 76-2-72 | 130 | 17 | 0 | 1 | 2 | 71.0 | 120.0 | 0 | 0 | 7.59 | 10.31 | 29.4 |
| `simple` | 70-7-73 | 47 | 87 | 0 | 1 | 15 | 79.0 | 190.0 | 1 | 3 | 5.25 | 6.57 | 45.7 |
| `simple_perm` | 68-0-82 | 49 | 99 | 0 | 0 | 2 | 65.0 | 122.0 | 1 | 3 | 5.47 | 6.74 | 32.8 |

| cell | quiet turns | SWAP pairs | clean/mutual | RECOVER/g | center | diamond | +ties | neutral | dropped | trunc | mm depth |
|---|---|---|---|---|---|---|---|---|---|---|---|
| `legacy` | 16112/16970 | 530 | 152/787 | 6.37 | 0.540 | 0.352 | 37380 | 37412 | 1772 | 16935 | 4.74 |
| `legacy_perm` | 10689/11641 | 260 | 94/978 | 7.05 | 0.227 | 0.290 | 13692 | 13770 | 852 | 11718 | 5.10 |
| `edge` | 18232/18747 | **930** | 95/441 | 3.70 | **0.640** | **0.512** | **110922** | 110958 | **2766** | 18559 | 4.98 |
| `edge_perm` | 12227/12998 | 441 | 138/684 | 5.72 | 0.380 | 0.469 | 43777 | 43845 | 1397 | 12888 | 5.40 |
| `deck` | 12103/13082 | 202 | 94/994 | 7.45 | 0.227 | 0.266 | 8798 | 8826 | 772 | 13131 | 5.16 |
| `deck_perm` | 10699/11686 | 126 | 90/1027 | 7.79 | 0.180 | 0.271 | 9597 | 9735 | 748 | 11773 | 5.32 |
| `simple` | 12992/13702 | 385 | 132/625 | 5.47 | 0.320 | 0.434 | 31718 | 31734 | 1093 | 13612 | 5.35 |
| `simple_perm` | 10063/10815 | 173 | 131/670 | 5.77 | 0.240 | 0.454 | 26369 | 26455 | 1089 | 10750 | 5.77 |

Search fallback is **0** on every cell. Truncation is large under
`nodes:33000` (10k–18k truncated plies / cell); that is a budget limit,
not a rules bug. Actions/turn stay ~1.00–1.01 (ordinary single actions).

Draft / cap (second compare table in `COMPARE.txt`): type-cap skips 200
on uncapped cells and 221–224 on color-capped cells; ring_tight 260–264
uncapped vs 206–213 capped; colors/bench 2.85–2.88 uncapped vs **4.59**
capped.

## Headlines (reported, not retuned)

1. **`edge` stagnates.** 41/150 games hit the 200-turn cap (p90=200,
   median 120). Mean longest quiet run **75**. Repeated SWAP pairs **930**.
   Center occupancy 0.640, diamond 0.512. Extremum without color-cap is
   the quietest, most center-sitting cell. This is left as-is.

2. **`simple` / `simple_perm` cut stalls vs `edge`.** Same extremum
   scoring, color-capped deals: turn-limit 15 and 2 vs `edge` 41.
   37 of 41 `edge` stalls finish under `simple` on the same seed (usually
   lockout or score). `simple_perm` is 68-0-82 with only 2 turn-limits.

3. **`deck` P1 51-5-94 is real.** Additive + color-cap on the same deals
   as `simple` (fingerprints match) yields P2 94 wins, 71 of them on
   score. `simple` on those deals is 70-7-73. Color-cap alone does not
   explain the skew; additive routing on the more colorful benches does.

4. **Palette perm is not a seat swap.** P1 fingerprints match; P2 is an
   exact 3-cycle. W-D-L still moves (e.g. `legacy` 66-7-77 vs
   `legacy_perm` 87-2-61) because P2's colors change and search sees a
   different game. Two seed blocks, not 75 verified seat swaps.

## Qualitative traces (seed + turn)

Replay any of these from the cell `games.jsonl.gz` (`apa-kan-h2h
validate` already covered every seed).

### `edge` turn-limit stalls (41/150)

Of 41 stalls, **32 occupy the center at the end** (mean 4.0 diamond
slots filled). Five games have **quiet_max=200** — zero enemy removals
for the entire game, scores still 0–0:

- **seed 10309, t200** — draw `turn_limit`, scores empty. 15 ADD, 134
  MOVE, 51 SWAP, 0 RECOVER. Last plies SWAP/MOVE around the center
  (t189 P1 MOVE 22→0, t191 SWAP 12→0, t199 SWAP 18→0) with 10–14
  positive ties and no captures. Pair (176511564, 4185332399) SWAPs
  **12×**.
- **seed 10324, t200** / **340, t200** / **10348, t200** / **368, t200**
  — same zero-capture draw pattern. **368** is MOVE-only after 9 ADDs
  (191 MOVE, 0 SWAP).

Heavy SWAP stall (not zero-capture):

- **seed 301, t200** — P1 wins on turn-limit 3–2. 72 SWAPs; one pair
  repeats **12×**. Late plies still SWAP onto node 0 (t191–t193). Same
  seed under `simple` ends **t71 score**; under `legacy` **t104 score**.
- **seed 326, t200** — 97 SWAPs, 24 distinct repeated pairs, diamond 7/8
  occupied. `simple` on 326 is itself a stall (t200); `legacy` is t103
  lockout.

Stall overlap: `edge`∩`simple` = 4 seeds; `edge`∩`legacy` = 4. Extremum
creates stalls that additive Capture E and color-capped extremum mostly
avoid.

### Single `edge` elimination (`elim=1`)

- **seed 10336, t153** — P2 wins `elimination` 3–2. Only elimination in
  the 1,200-game matrix. 24 ADD, 75 MOVE, 50 SWAP, 5 RECOVER. Captures
  are mutual ADDs (t115, t125, t138, t146, t153). Last sequence: t152
  P2 RECOVER, t153 P1 ADD→20 (enemy 1 + self 1 → 3–2), then P2 RECOVER
  and P1 is no longer alive. Center occupied, 4 diamond slots. Same seed
  under `simple` is a **t200 turn_limit**; under `legacy` t86 lockout.
  Rare, replayable, not a rules bug.

### Repeated SWAP loops

- **`edge` seed 301, t200** — max pair 12×, 13 repeated pairs, 72 SWAPs
  (cell has 930 repeated-pair events, the matrix high).
- **`edge` seed 10309, t200** — 12× on (176511564, 4185332399) with
  **no captures all game**.
- **`edge_perm` seed 10345, t200** — max pair **14×** (matrix high for a
  single pair).
- **`legacy` seed 322, t156** — 12× SWAP pair, P1 score 5–1 (already in
  the legacy write-up). `simple` on 322 is t47 lockout.

### How `simple` / `simple_perm` cut stalls vs `edge` / `legacy`

Same seed, `edge` stall vs `simple` finish (37 of 41):

| seed | `edge` | `simple` | `legacy` |
|---|---|---|---|
| 301 | t200 turn_limit | t71 score | t104 score |
| 309 | t200 turn_limit | t86 score | t70 score |
| 313 | t200 turn_limit | t50 lockout | t177 score |
| 320 | t200 turn_limit | t40 lockout | t103 lockout |
| 334 | t200 turn_limit | t47 lockout | t127 score |
| 337 | t200 turn_limit | t86 lockout | t44 score |
| 338 | t200 turn_limit | t98 score | t200 turn_limit |

`simple` lockouts can be short: **seed 310, t12** P2 `locked_out` (same
seed `edge` t73 lockout). `simple_perm` has only 2 turn-limits (306,
332) and **0 draws**.

Color-cap + extremum (`simple`) still lockouts 87/150 — more decisive
than `legacy` (47 lockouts) but far fewer 200-turn sits than `edge`.

### `deck` P1 51-5-94

P2 wins 94 (71 score, 21 lockout, 2 turn-limit); P1 51 (38 score, 12
lockout, 1 repetition); 5 draws. Short P2 score wins, center often
empty:

- **seed 329, t35** — P2 score 2–5. t35 P2 MOVE 5→24 (mutual). Center
  empty, 1 diamond slot. Same seed `simple`: t81 P1 lockout.
- **seed 10330, t37** — P2 score 1–5 via t37 ADD→6 (mutual). `simple`:
  t40 P2 lockout.
- **seed 10366, t41** — P2 score 3–5; t41 P2 MOVE 7→0 (enemy 1, self 3).
  `simple`: t83 P1 lockout.

Colorful benches (4.59 colors vs 2.85) plus additive support make
faster score races than `simple`'s extremum on the **same** deals.
`deck_perm` flips to 76-2-72 (P1 ahead) — another reminder that perm is
not a seat swap.

### Center-sitting vs perimeter / dropped support

`edge` end occupancy is the high-water mark (center 0.640, diamond
0.512). `deck` sits least (0.227 / 0.266). Among turn-limit games:
`edge` 32/41 still on center; `deck` 4/7 and mean 1.57 diamond slots.

Dropped support (MOVE origins where additive would count a neighbor and
extremum drops it) is highest on `edge` (2766) and lowest on the
color-capped additive cells (`deck` 772, `deck_perm` 748). Examples:

- `legacy` **10312 t159** MOVE 15→13, dropped_support=4, +ties=8 (the
  194-quiet stall).
- `edge` **10357 t79** MOVE 19→23, dropped_support=3, +ties=16 (a
  turn-limit game).
- `edge` **10356 t20** MOVE 5→24, dropped_support=3, +ties=10.

Almost every recorded (0,0) contact is still a **positive tie**
(`edge` 110922/110958). Telemetry is read-only; scoring/hashes unchanged.

## Limitations (honest)

- Light budget `nodes:33000,iters:650` truncates 10k–18k search plies
  per cell (0 fallback). Deeper exactplay could change some 200-turn
  sits; it was not rerun.
- Seed design is two blocks (300–374, 10300–10374), **not** 75 seat
  swaps. Perm twins permute P2's palette only.
- `edge` stagnation (41/150 turn-limit, SWAP 930, center-sitting) is
  reported in full. **No rules were retuned.**
- n=150 / cell is enough to see the stall and skew patterns, not a
  production rating.

## Smoke (engine SHA, `--games 2`, all 8 cells)

All 8 cells ran with `--games 2` (seeds 300, 301, 10300, 10301). Every
gzip JSONL `apa-kan-h2h validate` **PASS**. `--jobs 1` vs `--jobs 4` on
`simple`: JSONL byte-identical (`sha256 59b3cf07…`), no `search_ms`.

## Issues

- No correctness, draft-feasibility, or replay failures on any of the
  1,200 games.
- No unexpected fingerprint mismatches.
- `ai::tests::minimax_takes_immediate_petal_majority_win` flaked once
  under a full `--lib` load during glue (80 ms wall-clock search) and
  passed in isolation; unrelated to Stage 1 scoring.
