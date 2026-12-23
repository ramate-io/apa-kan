# RULES skeleton — H2H simplified (#127)

Filled in as #125–#126 and #128–#131 land. This file is the OTB / bench
companion for `README.md`. Live defaults stay Capture E from #119 until a
later explicit switch.

## Shared (all Stage 1 and Stage 3 cells)

- Board: near-side rosette-8. P1 home diamond `{17,18,19,20}`, P2 `{5,6,7,8}`.
- Same mixed 27-tile collection by default (`--same-deck on`). Ring-count
  weights 10/3/1 on Capture E. P2 palette permutation is an explicit
  diagnostic (`--mirror-palette permute`), not a seat swap.
- Draft 7 secretly, reveal, +4 to a public bench of 11.
- Capture E routing, shared graveyard, RECOVER oldest shared tile, local
  captures, CLAIM, surround flip, adjacent normal-single SWAP, no-echo and
  two-ply return, alternating team opening ADDs, unlimited spawn, strict
  suicide ADD.
- Ordinary single actions unless `--turn-mode two-phase` (#128).
- Light H2H: release, `--no-default-features`, exactplay minimax vs
  minimax, search picker, zags on, zag-mismatch SUM, nodes:33000,iters:650,
  seed 300, 75×2, no depth probe, no scripted tactics.

## Stage 1 treatments

| Label | What changes vs Capture E (#119) | Status |
|---|---|---|
| `legacy` | nothing | **150 games done** (`--ruleset capture-e`) |
| `edge` | `--channel-mode extremum` and resolved friendly support | wired; **fan-out** 150 games |
| `deck` | `--bench-color-ring-cap 5 --bench-ring-cap 17`, zero color drift when the color cap is on | wired; **fan-out** 150 games |
| `simple` | both (`--ruleset capture-simple`) | wired; **fan-out** 150 games |

`legacy_perm` / `edge_perm` / `deck_perm` / `simple_perm` also remain for
fan-out (`--mirror-palette permute`). See `RESULTS.md`.

Adjudication for Stage 1: first to five opponent captures with a strict
lead, self-captures worth zero, Capture E elimination, lockout, repetition,
200-turn limit. Report pick failures, resamples/repairs, cap saturation,
single/double/triple shares, colors per bench, tie frequency, **neutral
edges**, **dropped support**, and clean vs mutual capture rates. Color-capped
sampling zeros drift: collection fingerprints differ from `legacy`/`edge`
by design. Neutral-edge, positive-tie (`tie_freq`), and dropped-support
counters are filled read-only at log time from the post-action board
(MOVE origin neighbors for dropped support). They do not change scoring,
legality, or search hashes. Draft pick-failures / resamples / repairs
come from `SetupLog.draft` (`DraftDiagnostics`), not a second copy on
`GameLog.draft`.

## Stage 3 treatments (after the verified Stage 1 SHA)

| Preset | Objective | Turn |
|---|---|---|
| `capture-simple` | Stage 1 simple (score to 5) | `single` (reuse Stage 1 if equivalent) and `two-phase` |
| `extinction` | restore both marks by the end of the reply (#129) | both |
| `clean-capture` | first clean opposing removal (#130) | both |
| `clean-breakthrough` | clean capture of a defender in its home diamond (#131); reuses #130's predicate | both |

No extraction, compulsory exit, forced ADD after opening, alternative tie
rules, or bonus objectives in the main matrix. Capture points are **not**
a victory for the three new objectives. One search budget per complete
player turn (both phases).

## Integration notes for this runner

- `--channel-mode extremum` is accepted on `apa-kan` and `apa-kan-bench`
  (`ChannelMode::parse("extremum")`). `RulesLog.bench_color_ring_cap`
  maps through `to_rules()`; a missing field is 0.
- `--bench-color-ring-cap` and `--ruleset capture-simple` are live on this
  stack (#126). `capture-e` replay and live defaults are unchanged.
- `--turn-mode` and the new presets arrive with #128–#131.
- JSONL optional fields for flips, search nodes/truncation/fallback,
  fingerprints, draft shares, `phase`, `clean`, `missing_marks` are already
  defined so those PRs can fill them without a schema bump.
- Wall-clock `search_ms` is never serialized.
