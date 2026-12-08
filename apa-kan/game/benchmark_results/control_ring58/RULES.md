# Outer-ring 5/8 control (`--ruleset control-ring58`)

Capture-e movement plus a live control-point win on the **eight outer-ring
tips**, first to occupy 5 of 8. The original 5-of-9 center+inner game with
the same movement package is `--ruleset control-capture`.

Holding is unchanged from live control: occupy at least `--control-n` (5)
of the configured `--control-set` for `--control-hold-turns` (1) consecutive
own turns. CLAIM is still the capture action (remove an overwhelmed tile);
it is not a special "claim this control point" action.

```text
apa-kan --ruleset control-ring58
# equivalent flags (later flags override the preset):
apa-kan --ruleset control-capture --control-set outer-ring --control-n 5
```

`--ruleset control` is still the live default (2-2-1-1, no capture-e
movement, center+inner 5-of-9). These hybrids do not change that.

## What the preset sets

`control-ring58` = `--ruleset capture-e` movement, then `--objective control`
and `--control-set outer-ring`. `control-capture` is the same with
`--control-set center-inner`. Both keep cascade, ratchet reward, and
`control_n = 5`.

| field | control (live default) | control-capture | control-ring58 |
|---|---|---|---|
| objective | control | control | control |
| control set | center + 8 inner (9) | center + 8 inner (9) | 8 outer tips |
| occupy / hold | 5 / 1 own turn | 5 / 1 own turn | 5 / 1 own turn |
| cascade 5→2 | on | on | on |
| opening | 2-2-1-1 | 1-1-1-1 | 1-1-1-1 |
| unlimited spawn, graveyard, routing E | off | on | on |
| team spawn, L1/L3, cap 17, surround-flip | off | on | on |
| no-suicide-add, strict-suicide-add | off | on | on |
| no-return 2, no-immediate-return, repetition-ends | off | on | on |

Outer tips on the default rosette: `4 7 10 13 15 19 22 24`. None of those
are open-spawn nodes. Two sit in the team-spawn diamonds (P2 node 7, P1
node 19), so under team spawn each side can ADD onto one control point;
the other six need a MOVE/SWAP out from the diamond.

Repetition-ends still resolves by capture score. Under a control objective
those scores stay 0–0, so a threefold is a draw.

## Eval (no playstyle hints)

Bots keep the existing `control_count` race-score term (`240` / `280` in
exactplay) and the per-bot geometry knobs. Occupying a node in the
configured control set uses `eval_inner_ring`; `eval_center_occ` /
`eval_center_pressure` apply only when the set includes the center. No
order biases, pick biases, or scripted "go to the ring" hints.

## Bench

Light package, release, `--no-default-features`, SUM, reconstructable
JSONL. Only these four cells: the new ruleset, its color-permuted twin,
and the same pair for the original control-point game with capture-e
movement.

```bash
apa-kan/game/benchmark_results/control_ring58/run_h2h.sh ring58
apa-kan/game/benchmark_results/control_ring58/run_h2h.sh ring58_perm
apa-kan/game/benchmark_results/control_ring58/run_h2h.sh capture
apa-kan/game/benchmark_results/control_ring58/run_h2h.sh capture_perm
```
