#!/usr/bin/env bash
# Light 150-game package for capture-d/e/f1/f2 routing (Liam t301u).
# Same flags as team_spawn/run_h2h.sh; later --ruleset overrides opening-double.
set -euo pipefail
repo="$(cd "$(dirname "$0")/../../../.." && pwd)"
cd "$repo"
out="apa-kan/game/benchmark_results/capture_routing"
mkdir -p "$out"
BIN="${APA_KAN_BENCH:-/workspace/apa-kan-capture-e-cargo/release/apa-kan-bench}"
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
  --pairings minimax:minimax,minimax:minimax
  --games 75
  --seed 300
)

run_cell() {
  local name="$1"
  shift
  echo "==> $(date -Iseconds) $name $*"
  "$BIN" \
    "${common[@]}" \
    "$@" \
    --out "$out/${name}.txt" \
    --record "$out/${name}_record.txt" \
    --games-log "$out/${name}.jsonl.gz" \
    --label "capture_routing ${name}"
  echo "==> $(date -Iseconds) done $name"
}

cfg="${1:-}"
case "$cfg" in
  ce) run_cell h2h_ce_mm --ruleset capture-e ;;
  ce_perm) run_cell h2h_ce_perm_mm --ruleset capture-e --mirror-palette permute ;;
  cf1) run_cell h2h_cf1_mm --ruleset capture-f1 ;;
  cf1_perm) run_cell h2h_cf1_perm_mm --ruleset capture-f1 --mirror-palette permute ;;
  cf2) run_cell h2h_cf2_mm --ruleset capture-f2 ;;
  cf2_perm) run_cell h2h_cf2_perm_mm --ruleset capture-f2 --mirror-palette permute ;;
  *)
    echo "usage: $0 [ce|ce_perm|cf1|cf1_perm|cf2|cf2_perm]" >&2
    exit 2
    ;;
esac
