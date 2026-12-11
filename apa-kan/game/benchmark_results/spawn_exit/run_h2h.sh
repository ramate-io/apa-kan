#!/usr/bin/env bash
# Spawn-exit V3/V4/V5 vs capture-e baseline. Liam-standard light package:
# release, --no-default-features, nodes:33000,iters:650, exactplay,
# zag-mismatch sum. 75 deals x 2 seats, seed 300. Color-permuted twins use
# --mirror-palette permute. See RULES.md.
#
# Usage:
#   run_h2h.sh smoke              # 1-game mm-mm per ruleset
#   run_h2h.sh capture|capture_perm
#   run_h2h.sh v3|v3_perm|v4|v4_perm|v5|v5_perm
#   run_h2h.sh extract|extract_perm   # phase 2 first-occupy
#   run_h2h.sh n2|n3|n4|streak|streak_stepon  (+ _perm)
#   run_h2h.sh streak_color|streak_color_perm  # color-cap 5 + cost-cap 22, ring-cap off
#   run_h2h.sh streak_color_noscore|streak_color_noscore_perm  # same + --score-target 0
set -euo pipefail
repo="$(cd "$(dirname "$0")/../../../.." && pwd)"
cd "$repo"
out="apa-kan/game/benchmark_results/spawn_exit"
mkdir -p "$out"

BIN="${APA_KAN_BENCH:-target/release/apa-kan-bench}"
if [[ ! -x "$BIN" ]]; then
  cargo build --release --no-default-features -p apa-kan --bin apa-kan-bench
  BIN="target/release/apa-kan-bench"
fi

LIGHT="nodes:33000,iters:650"

common=(
  --zags on
  --zag-mismatch sum
  --endgame-rule control-cascade
  --cascade-turn-gain on
  --cascade-winner-swap on
  --ratchet-cascade on
  --capture-mode local-claim
  --no-same-piece-twice off
  --opening-double on
  --pick search
  --same-deck on
  --search-profile exactplay
  --jobs 4
  --no-depth-probe
  --budget "$LIGHT"
)

mm_pair=(--pairings minimax:minimax,minimax:minimax)
PERM=(--mirror-palette permute)

run_one() {
  local name="$1"
  shift
  echo "==> $(date -Iseconds) $name $*"
  "$BIN" \
    "${common[@]}" \
    "$@" \
    --out "$out/${name}.txt" \
    --record "$out/${name}_record.txt" \
    --games-log "$out/${name}.jsonl.gz" \
    --label "spawn_exit ${name}"
  echo "==> $(date -Iseconds) done $name"
}

cfg="${1:-smoke}"
case "$cfg" in
  smoke)
    run_one smoke_capture "${mm_pair[@]}" --games 1 --seed 300 --ruleset capture
    run_one smoke_v3 "${mm_pair[@]}" --games 1 --seed 300 --ruleset capture-v3
    run_one smoke_v4 "${mm_pair[@]}" --games 1 --seed 300 --ruleset capture-v4
    run_one smoke_v5 "${mm_pair[@]}" --games 1 --seed 300 --ruleset capture-v5
    ;;
  capture) run_one h2h_capture_mm "${mm_pair[@]}" --games 75 --seed 300 --ruleset capture ;;
  capture_perm) run_one h2h_capture_perm_mm "${mm_pair[@]}" --games 75 --seed 300 --ruleset capture "${PERM[@]}" ;;
  v3) run_one h2h_v3_mm "${mm_pair[@]}" --games 75 --seed 300 --ruleset capture-v3 ;;
  v3_perm) run_one h2h_v3_perm_mm "${mm_pair[@]}" --games 75 --seed 300 --ruleset capture-v3 "${PERM[@]}" ;;
  v4) run_one h2h_v4_mm "${mm_pair[@]}" --games 75 --seed 300 --ruleset capture-v4 ;;
  v4_perm) run_one h2h_v4_perm_mm "${mm_pair[@]}" --games 75 --seed 300 --ruleset capture-v4 "${PERM[@]}" ;;
  v5) run_one h2h_v5_mm "${mm_pair[@]}" --games 75 --seed 300 --ruleset capture-v5 ;;
  v5_perm) run_one h2h_v5_perm_mm "${mm_pair[@]}" --games 75 --seed 300 --ruleset capture-v5 "${PERM[@]}" ;;
  extract) run_one h2h_extract_mm "${mm_pair[@]}" --games 75 --seed 300 --ruleset capture-extract ;;
  extract_perm) run_one h2h_extract_perm_mm "${mm_pair[@]}" --games 75 --seed 300 --ruleset capture-extract "${PERM[@]}" ;;
  n2) run_one h2h_extract_n2_mm "${mm_pair[@]}" --games 75 --seed 300 --ruleset capture-extract-n2 ;;
  n2_perm) run_one h2h_extract_n2_perm_mm "${mm_pair[@]}" --games 75 --seed 300 --ruleset capture-extract-n2 "${PERM[@]}" ;;
  n3) run_one h2h_extract_n3_mm "${mm_pair[@]}" --games 75 --seed 300 --ruleset capture-extract-n3 ;;
  n3_perm) run_one h2h_extract_n3_perm_mm "${mm_pair[@]}" --games 75 --seed 300 --ruleset capture-extract-n3 "${PERM[@]}" ;;
  n4) run_one h2h_extract_n4_mm "${mm_pair[@]}" --games 75 --seed 300 --ruleset capture-extract-n4 ;;
  n4_perm) run_one h2h_extract_n4_perm_mm "${mm_pair[@]}" --games 75 --seed 300 --ruleset capture-extract-n4 "${PERM[@]}" ;;
  streak) run_one h2h_extract_streak_mm "${mm_pair[@]}" --games 75 --seed 300 --ruleset capture-extract-streak ;;
  streak_perm) run_one h2h_extract_streak_perm_mm "${mm_pair[@]}" --games 75 --seed 300 --ruleset capture-extract-streak "${PERM[@]}" ;;
  streak_stepon) run_one h2h_extract_streak_stepon_mm "${mm_pair[@]}" --games 75 --seed 300 --ruleset capture-extract-streak-stepon ;;
  streak_stepon_perm) run_one h2h_extract_streak_stepon_perm_mm "${mm_pair[@]}" --games 75 --seed 300 --ruleset capture-extract-streak-stepon "${PERM[@]}" ;;
  streak_color) run_one h2h_extract_streak_color_mm "${mm_pair[@]}" --games 75 --seed 300 --ruleset capture-extract-streak --bench-ring-cap 0 --bench-color-ring-cap 5 --bench-cost-cap 22 ;;
  streak_color_perm) run_one h2h_extract_streak_color_perm_mm "${mm_pair[@]}" --games 75 --seed 300 --ruleset capture-extract-streak --bench-ring-cap 0 --bench-color-ring-cap 5 --bench-cost-cap 22 "${PERM[@]}" ;;
  streak_color_noscore) run_one h2h_extract_streak_color_noscore_mm "${mm_pair[@]}" --games 75 --seed 300 --ruleset capture-extract-streak --bench-ring-cap 0 --bench-color-ring-cap 5 --bench-cost-cap 22 --score-target 0 ;;
  streak_color_noscore_perm) run_one h2h_extract_streak_color_noscore_perm_mm "${mm_pair[@]}" --games 75 --seed 300 --ruleset capture-extract-streak --bench-ring-cap 0 --bench-color-ring-cap 5 --bench-cost-cap 22 --score-target 0 "${PERM[@]}" ;;
  *)
    echo "usage: $0 [smoke|capture[_perm]|v3[_perm]|v4[_perm]|v5[_perm]|extract[_perm]|n2[_perm]|n3[_perm]|n4[_perm]|streak[_perm]|streak_stepon[_perm]|streak_color[_perm]|streak_color_noscore[_perm]]" >&2
    exit 2
    ;;
esac
