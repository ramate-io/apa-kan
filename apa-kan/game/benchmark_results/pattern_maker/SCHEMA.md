# Pattern Maker JSONL schema contract (#139)

Optional fields so `#134`, `#137`, and `#138` can fill logs without a schema
bump. **Every new field is `#[serde(default)]` and omitted when empty / `None`.**
Stage 1 `h2h_simplified` JSONL and `--ruleset pattern-pairs` smoke logs stay
valid. Unknown extra keys are ignored.

`apa-kan-h2h summary` / `compare` / `pattern` parse these when present and
reconstruct fortress / defense / fork metrics from engine replay when absent.

## Already on this stack (#133 / #128)

| location | field | meaning |
|---|---|---|
| `EndLog.reason` | `pattern` / `simultaneous_pattern` | PascalCase `Pattern` / `SimultaneousPattern` also parse |
| `EndLog.pattern_hits[]` | `player`, `family`, `nodes[4]`, `provenance`, `phase` | winning / simultaneous masks |
| `GameLog.turn_mode` | `two-phase` or omitted (`single`) | |
| `ActionLog.phase` | `prep` / `move` / `skip-prep` | omitted in single mode |
| `ActionLog.turn_id` | completed-player-turn id | two-phase |

## GameLog (match-level, `#134` / `#137` / `#138`)

| field | example | when absent |
|---|---|---|
| `pattern_book` | `"bridge,constellation,wheel"` | fixed pairs matcher |
| `pattern_catalog` | `"pattern-book-134-v1"` | implicit crescent+twins |
| `pattern_masks_fp` | 16-hex `PatternSet::identity` | recomputed on replay |
| `pattern_finish` | `instant` / `hold` / `double` | instant |
| `must_add` | `off` / `soft` | off |

`RulesLog` mirrors `pattern_book`, `pattern_finish`, `must_add` as empty-omitted
strings so a rules dump is reconstructable. They are **not** live `RuleSet`
knobs on this PR (those land in `#134`/`#137`/`#138`).

## EndLog extras (`#137`)

| field | meaning |
|---|---|
| `pattern_phase` | completing action two-phase label when it differs from `hits[].phase` |
| `hold_converted` | pending hold survived the complete reply |
| `hold_broken` | complete reply cleared pending masks |
| `double_circles` | distinct provenance ids among winning masks (`1` = single-circle double) |

## ActionLog extras (all `Option`, omitted on Stage 1 / pairs)

Defense / fork (`#135` / `#139` reconstruct if missing):

- `pattern_threats` — geometric 1-away count after the action
- `pattern_two_gaps` — distinct 2-of-4 masks
- `pattern_legal_completions` — distinct legal finishing actions
- `pattern_saving_replies` — complete replies that leave 0 legal finishes
- `pattern_forced_loss` — every complete reply still loses
- `pattern_threat_broken` — this reply cleared the opponent 1-away set
- `pattern_counter_created` — this reply created the mover's own threat/finish

Hold (`#137`):

- `hold_pending` / `hold_broken` / `hold_converted`

Soft Must Add (`#138`):

- `must_add_bind` — the rule bound this turn
- `must_add_would_bind` — a hole existed that would bind if the rule were on
- `must_add_unique_replies` — `1` = unique legal complete reply under the bind
- `must_add_full_diamond` — own four home nodes occupied at turn entry
- `must_add_hole_opened` — this action vacated an opponent home node

## FinalLog extras

`p1_graveyard` / `p2_graveyard` (`TileLog` lists, oldest first). Omitted when
empty so older logs stay byte-identical. `apa-kan-h2h validate` compares
per-seat board ownership, benches, graveyard (when logged), objective masks,
last-action phase, and end reason.

## Fork classes (`apa-kan-h2h forks`)

Inspected on the first 5 seeds of each block (`300–304` and `10300–10304`
on the default schedule; `--per-block` overrides). Complete legal responses
= one full player turn (two-phase: prep+main or skip+main).

| class | definition |
|---|---|
| `two_geometric_gaps` | ≥2 distinct 1-away missing sites (the #133 two-way) |
| `legal_double_threat` | some complete reply leaves the attacker ≥2 legal finishes |
| `unavoidable_fork` | 0 saving complete replies (forced) |
| `single_threat` | one geometric 1-away, saving replies exist |
| `no_threat` | sample seed never reached a 1-away |
| `unknown` | `legal_actions` exceeded 80, or a reply deeper than two actions |

Coverage = `(inspected − unknown) / inspected`.
