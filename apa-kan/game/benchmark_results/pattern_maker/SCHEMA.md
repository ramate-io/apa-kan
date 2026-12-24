# Pattern Maker JSONL schema contract (#139)

Optional fields filled by `#134`, `#137`, and `#138`. **Every new field is
`#[serde(default)]` and omitted when empty / `None` / false / zero.** Stage 1
`h2h_simplified` JSONL and capture-e / capture-simple logs stay byte-identical.
Unknown extra keys are ignored.

`apa-kan-h2h summary` / `compare` / `pattern` / `forks` parse these when present
and reconstruct fortress / defense / fork metrics from engine replay when
absent. Live defaults (`capture-e`, `capture-simple`, `pattern-pairs` default
`--turn-mode single --pattern-finish instant --must-add off`) are unchanged.

## Already on this stack (#133 / #128)

| location | field | meaning |
|---|---|---|
| `EndLog.reason` | `pattern` / `simultaneous_pattern` | PascalCase aliases also parse; `#137` adds `pattern_hold` / `double_pattern` |
| `EndLog.pattern_hits[]` | `player`, `family`, `nodes[4]`, `provenance`, `phase` | winning / simultaneous masks |
| `GameLog.turn_mode` | `two-phase` or omitted (`single`) | |
| `ActionLog.phase` | `prep` / `move` / `skip-prep` | omitted in single mode |
| `ActionLog.turn_id` | completed-player-turn id | two-phase |

## GameLog (match-level, `#134` / `#137` / `#138`)

| field | example | when absent |
|---|---|---|
| `pattern_book` | `"constellation,crescent,twins"` (canonical sorted IDs) | fixed pairs matcher |
| `pattern_catalog` | `"pattern-book-134-v1"` | implicit crescent+twins |
| `pattern_masks_fp` | 16-hex `PatternSet::identity` | recomputed on replay |
| `pattern_finish` | `hold` / `double` | omitted on `instant` |
| `must_add` | `soft` | omitted when off |

CLI `--pattern-book crescent,twins,constellation` (issue-table / `DEFAULT_TRIPLE`
display order) canonicalizes to `constellation,crescent,twins`. Frozen
challenger (`MANIFEST.json`, PR #143) is `bridge,constellation,wheel`. Card
order never affects rules or search.

## RulesLog

Mirrors the GameLog knobs as empty-omitted strings so a rules dump is
reconstructable:

| field | when omitted |
|---|---|
| `pattern_book` | `--ruleset pattern-pairs` / older logs |
| `pattern_catalog` | when `pattern_book` is empty |
| `pattern_set_identity` | hex identity; replay checks when present |
| `pattern_finish` | `instant` (historical pattern-pairs stay identical) |
| `must_add` | `off` |

## EndLog extras (`#137`)

| field | values | meaning |
|---|---|---|
| `pattern_hits` | mask objects | winning / simultaneous masks |
| `pattern_double_kind` | `single-circle` / `multi-circle` | double-pattern win geometry |
| `pattern_hold_reason` | `survived` / `priority_over_counter` / `broken` / … | hold conversion or break |
| `pattern_phase` | `prep` / `move` / `skip-prep` | completing action two-phase label |
| `reason` | `pattern_hold` / `double_pattern` | in addition to `pattern` / `simultaneous_pattern` |

## ActionLog extras (`#137` / `#138`)

Hold (`#137`; omitted unless `--pattern-finish hold`):

| field | values |
|---|---|
| `pattern_hold_player` | `1` / `2` |
| `pattern_hold_masks` | threatened 4-node hits |
| `pattern_hold_event` | `threat` / `reply_survived` / `reply_broken` |
| `pattern_hold_reason` | `armed` / `survived` / `broken` / `replaced` / `priority_over_counter` |

Soft Must Add (`#138`; omitted when false / zero so capture-e / capture-simple
stay byte-identical):

| field | meaning |
|---|---|
| `must_add_bind` | flag on and a candidate set exists |
| `must_add_would_bind` | a candidate set would exist (filled even when the flag is off, on pattern-pairs) |
| `must_add_safe` | safe (and, in two-phase, completable) ADD count |
| `must_add_full_diamond` | mover’s four home nodes all occupied |
| `must_add_one_reply` | exactly one legal complete reply after gating |
| `must_add_hole` | opponent’s previous action opened a hole on the mover’s diamond |
| `must_add_forced_win` | this ADD won while the rule was bound |
| `must_add_stall` | full-diamond evasion or a one-reply bind |

Defense / fork (optional; `apa-kan-h2h pattern` / `forks` reconstruct when
absent):

- `pattern_threats` — geometric 1-away count after the action
- `pattern_two_gaps` — distinct 2-of-4 masks
- `pattern_legal_completions` — distinct legal finishing actions
- `pattern_saving_replies` — complete replies that leave 0 legal finishes
- `pattern_forced_loss` — every complete legal reply still loses
- `pattern_threat_broken` — this reply cleared the opponent 1-away set
- `pattern_counter_created` — this reply created the mover's own threat/finish

`apa-kan-h2h` cell summary line:

```
# must_add present= bind= would_bind= safe_sum= full_diamond= one_reply= holes= forced_wins= stalls=
```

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
