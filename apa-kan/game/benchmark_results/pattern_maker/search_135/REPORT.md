# Pattern Maker 3 — computational search (#135)

Offline analysis PR. **No live rule, preset, or #125/#126/#127 change.**

Catalog `pattern-book-134-v1`. Board `rosette-8`, center `0`.

## Reproduction

```text
cargo test -p apa-kan-core --lib pattern_
cargo fmt --check -- apa-kan/core/src/pattern_catalog.rs apa-kan/core/src/pattern_search.rs apa-kan/core/src/bin/pattern_search.rs apa-kan/core/src/lib.rs
cargo run -p apa-kan-core --bin apa-kan-pattern-search --release -- \
  --games apa-kan/game/benchmark_results/h2h_simplified/stage1/simple/games.jsonl.gz \
  --out apa-kan/game/benchmark_results/pattern_maker/search_135 \
  --legal-max-games 16 --fork-max 80
```

Selection block **300–374** only. Held-out **10300–10374** is reported after the freeze. Pattern Maker H2H was not inspected.

## Catalog counts (#134)

| Family | Masks | Unique running |
|---|---:|---:|
| `crescent` | 48 | 48 |
| `twins` | 24 | 72 |
| `constellation` | 6 | 78 |
| `crown` | 8 | 86 |
| `wheel` | 8 | 94 |
| `bridge` | 4 | 98 |
| `braid` | 16 | 114 |

**114 unique masks** across seven families (disjoint). Default `constellation,crescent,twins` union = **78**. Crescent+twins = **72** (#133 baseline). Cross ⊂ constellation.

Home diamonds: live engine P1 `{17,18,19,20}` (bottom), P2 `{5,6,7,8}` (top). Issue #135’s parenthetical P1/P2 labels are inverted relative to `rosette-8.toml`; the node sets are the same. Every catalog mask has **no center** and **≤2** sites in either diamond.

I = `[1,3,6,9,12,16,18,21]`, O = `[24,4,7,10,13,15,19,22]`, S = `[2,5,8,11,14,17,20,23]`.

## Ranking (block 300–374)

Games 75 · actions 7082 · 35 triples.

### Top 10

| Rank | Triple | Score | Masks | Fortress | Balance | Complete | 1-away | Distinct vs default |
|---:|---|---:|---:|---:|---:|---:|---:|---:|
| 1 | `bridge,constellation,wheel` | 7.915 | 18 | 0.050 | 0.700 | 0.267 | 0.313 | 2 |
| 2 | `bridge,twins,wheel` | 7.440 | 36 | 0.303 | 0.909 | 0.440 | 0.535 | 2 |
| 3 | `constellation,twins,wheel` | 7.419 | 38 | 0.273 | 0.909 | 0.440 | 0.535 | 1 |
| 4 | `bridge,constellation,twins` | 6.972 | 34 | 0.379 | 0.828 | 0.387 | 0.516 | 1 |
| 5 | `constellation,crown,wheel` | 6.588 | 22 | 0.553 | 0.842 | 0.507 | 0.510 | 2 |
| 6 | `bridge,crown,wheel` | 6.521 | 20 | 0.579 | 0.842 | 0.507 | 0.500 | 3 |
| 7 | `crown,twins,wheel` | 6.499 | 40 | 0.591 | 0.864 | 0.587 | 0.618 | 2 |
| 8 | `bridge,crown,twins` | 6.408 | 36 | 0.651 | 0.884 | 0.573 | 0.578 | 2 |
| 9 | `bridge,crescent,twins` | 6.406 | 76 | 0.904 | 0.962 | 0.693 | 0.622 | 1 |
| 10 | `bridge,constellation,crown` | 6.388 | 18 | 0.703 | 0.919 | 0.493 | 0.469 | 2 |

### Bottom 5

| Rank | Triple | Score | Masks | Fortress | Complete |
|---:|---|---:|---:|---:|---:|
| 31 | `braid,bridge,crescent` | 5.480 | 68 | 0.926 | 0.720 |
| 32 | `braid,constellation,crown` | 5.460 | 30 | 0.826 | 0.613 |
| 33 | `constellation,crescent,wheel` | 5.371 | 62 | 0.900 | 0.667 |
| 34 | `braid,constellation,crescent` | 5.358 | 70 | 0.926 | 0.720 |
| 35 | `bridge,constellation,crescent` | 5.322 | 58 | 0.920 | 0.667 |

## Held-out 10300–10374 (not used for selection)

Games 75 · actions 6667.

Same top-10 / bottom-5 **ids** as selected ranking, with this block’s retrospective rates:

| Triple | Complete 300–374 | Complete holdout | Fortress 300–374 | Fortress holdout | Balance holdout |
|---|---:|---:|---:|---:|---:|
| `bridge,constellation,wheel` | 0.267 | 0.227 | 0.050 | 0.059 | 0.706 |
| `bridge,twins,wheel` | 0.440 | 0.440 | 0.303 | 0.394 | 0.909 |
| `constellation,twins,wheel` | 0.440 | 0.440 | 0.273 | 0.364 | 0.848 |
| `bridge,constellation,twins` | 0.387 | 0.373 | 0.379 | 0.464 | 1.000 |
| `constellation,crown,wheel` | 0.507 | 0.440 | 0.553 | 0.515 | 0.848 |
| `bridge,crown,wheel` | 0.507 | 0.453 | 0.579 | 0.529 | 0.882 |
| `crown,twins,wheel` | 0.587 | 0.560 | 0.591 | 0.595 | 0.952 |
| `bridge,crown,twins` | 0.573 | 0.520 | 0.651 | 0.667 | 0.974 |
| `bridge,crescent,twins` | 0.693 | 0.560 | 0.904 | 0.905 | 0.714 |
| `bridge,constellation,crown` | 0.493 | 0.400 | 0.703 | 0.600 | 0.867 |
| `bridge,constellation,crescent` | 0.667 | 0.533 | 0.920 | 0.900 | 0.650 |
| `braid,constellation,crescent` | 0.720 | 0.627 | 0.926 | 0.957 | 0.936 |
| `constellation,crescent,wheel` | 0.667 | 0.560 | 0.900 | 0.786 | 0.667 |
| `braid,constellation,crown` | 0.613 | 0.520 | 0.826 | 0.821 | 0.923 |
| `braid,bridge,crescent` | 0.720 | 0.613 | 0.926 | 0.978 | 0.957 |

## Frozen challenger

**`bridge,constellation,wheel`** for #139 config 8:

```text
--ruleset pattern-book --turn-mode single --pattern-book bridge,constellation,wheel
```

Score 7.915 on 300–374. Unique masks 18. Fortress share 0.050. Shared-prep rate 0.235. P1/P2 first 13/7. Distinct from default: 2 cards. Readability mean 4.7. Legal sample on this book: 80 immediate wins, 40 legal double-immediate, 47 forced forks, 33 false forks, 17 unknown (2-ply cap).

Held-out (after freeze): completion 0.227, fortress 0.059, balance 0.706, P1/P2 first 6/11.

Why this over alternatives: default `constellation,crescent,twins` is excluded. #135 asks for a book that does not reward home fortresses, so any challenger whose 300–374 fortress share is not at least 0.05 below the default is dropped (crescent+twins books sit at ~0.90 because incidental home-adjacent occupancy completes those cards). Among the remaining, take the best score, then prefer replacing **two or more** default cards if within 0.15, then lower fortress share. Weights put anti-fortress above raw shared-prep so a smaller, less automatic book can win.

Failure modes: Stage 1 bots were playing capture-simple, not the pattern objective, so completion rates are **incidental occupancy**. Geometric 1-away/2-gap counts are not legal forced wins. Home-diamond max occupancy is ≤2 by construction, so a pure fortress four-in-home is impossible; `fortress_share` is the fraction of first incidental completions that still use **two** own-home sites.

## Geometric vs legal evidence

- **Geometric 1-away / 2-gap / full mask**: occupancy subset tests on every post-resolution snapshot. Cheap and complete for both seed blocks.
- **Legal completion / forced fork**: `Game::legal_actions` + `apply` on a documented sample of 300–374 games. Immediate legal completions are counted for all 35 triples. 2-ply forced-fork checks spend the fork budget on the **frozen challenger** only. A forced fork requires two distinct 1-away sites for the player *not* to move, and every checked legal reply still leaves an immediate attacker completion, with no defensive pattern occupancy win. Anything not checked is `unknown` / `geometric-only`.
- Capture-simple endings (score/lockout) are **not** pattern wins; occupancy is scored independently.

Legal sample: 16 games (seeds [300, 301, 302, 303, 304, 305, 306, 307, 308, 309, 310, 311, 312, 313, 314, 315]), 1381 positions, fork cap documented in `legal_examples.json`.

Examples (frozen book first; see `legal_examples.json`):

- `false_fork` [legal-2ply] seed 300 turn 44 — geometric double 1-away on bridge,constellation,wheel but 2 saving replies / 0 defensive completions of 6
- `forced_fork` [legal-2ply] seed 300 turn 46 — attacker P1 has 2 distinct 1-away sites; all 2 replies leave an immediate win on bridge,constellation,wheel
- `false_fork` [legal-2ply] seed 302 turn 47 — geometric double 1-away on bridge,constellation,wheel but 9 saving replies / 0 defensive completions of 9
- `false_fork` [legal-2ply] seed 302 turn 49 — geometric double 1-away on bridge,constellation,wheel but 10 saving replies / 0 defensive completions of 10
- `forced_fork` [legal-2ply] seed 303 turn 86 — attacker P1 has 2 distinct 1-away sites; all 6 replies leave an immediate win on bridge,constellation,wheel
- `forced_fork` [legal-2ply] seed 303 turn 88 — attacker P1 has 2 distinct 1-away sites; all 7 replies leave an immediate win on bridge,constellation,wheel
- `legal_double_immediate` [legal] seed 300 turn 21 — side-to-move has 2 distinct legal pattern completions on braid,crescent,crown
- `legal_double_immediate` [legal] seed 300 turn 21 — side-to-move has 2 distinct legal pattern completions on braid,constellation,crown

## Discovery C(25,4)

- C(25,4) = **12650** (expected 12650)
- with center 0: **2024** (expected 2024)
- C(24,4) = **10626** (expected 10626)
- D8 orbits (no center): **712**
- orbits rejected (some placement >2 in a home diamond): **43**
- surviving orbits: **669**
- automorphisms: 16 — 16 maps = 8 rotations of 45° plus 8 reflections (octagonal dihedral). Issue #135 says D4 while specifying eight rotations and their reflections; this is that group.

Top novel 4-piece families (surviving, not already a catalog card):

| # | Nodes | Orbit | Class | Read | Diam | Trigger 300–374 | Score |
|---:|---|---:|---|---:|---:|---:|---:|
| 1 | `1,4,7,8` | 16 | printed-circle | 5.0 | 3 | 0.413 | 3.895 |
| 2 | `3,4,7,10` | 16 | crown-like | 4.0 | 3 | 0.627 | 3.844 |
| 3 | `4,7,10,13` | 8 | outer-ring | 5.0 | 3 | 0.307 | 3.672 |
| 4 | `1,2,4,8` | 16 | printed-circle | 5.0 | 3 | 0.227 | 3.615 |
| 5 | `1,2,7,9` | 16 | printed-circle | 5.0 | 3 | 0.227 | 3.589 |
| 6 | `1,3,6,12` | 16 | inner-ring | 5.0 | 2 | 0.200 | 3.575 |
| 7 | `1,3,4,7` | 16 | two-spoke | 4.0 | 3 | 0.533 | 3.550 |
| 8 | `3,4,6,7` | 8 | two-spoke | 4.0 | 2 | 0.440 | 3.439 |
| 9 | `1,3,9,12` | 8 | inner-ring | 5.0 | 2 | 0.173 | 3.410 |
| 10 | `1,3,9,16` | 16 | inner-ring | 5.0 | 2 | 0.173 | 3.410 |
| 11 | `4,7,9,13` | 16 | crown-like | 4.0 | 3 | 0.440 | 3.384 |
| 12 | `1,6,9,16` | 8 | inner-ring | 5.0 | 2 | 0.133 | 3.350 |

Diagrams: `diagrams/novel_01.svg` … and catalog / challenger cards. Newly discovered shapes are **recommendations only** — the live catalog is unchanged.

## What this does *not* claim

- Bots were not searching the pattern objective.
- Full legal move-search of every 1-away on all 150 games was not attempted; the sample is documented.
- No Pattern Maker H2H cell was run or peeked at.
- Nothing was merged to `main` or `cursor/stage1-integration-a22e`.
