#!/usr/bin/env bash
# Light 150-game package for control-ring58 vs control-capture (capture-e
# movement + live control). Liam-standard: release, --no-default-features,
# nodes:33000,iters:650, exactplay, zag-mismatch sum. 75 deals x 2 seats.
#
# Usage:
#   run_h2h.sh smoke            # 2-game mm-mm sanity per ruleset
#   run_h2h.sh ring58           # 150-game --ruleset control-ring58
#   run_h2h.sh ring58_perm      # same + --mirror-palette permute
#   run_h2h.sh capture          # 150-game --ruleset control-capture
#   run_h2h.sh capture_perm     # same + --mirror-palette permute
set -euo pipefail
repo="$(cd "$(dirname "$0")/../../../.." && pwd)"
cd "$repo"
out="apa-kan/game/benchmark_results/control_ring58"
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
  --pairings minimax:minimax,minimax:minimax
)
PERM=(--mirror-palette permute)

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
    --label "control_ring58 ${name}"
  echo "==> $(date -Iseconds) done $name"
}

cfg="${1:-}"
case "$cfg" in
  smoke)
    run_cell smoke_ring58 --games 1 --seed 300 --ruleset control-ring58
    run_cell smoke_capture --games 1 --seed 300 --ruleset control-capture
    ;;
  ring58) run_cell h2h_ring58_mm --games 75 --seed 300 --ruleset control-ring58 ;;
  ring58_perm) run_cell h2h_ring58_perm_mm --games 75 --seed 300 --ruleset control-ring58 "${PERM[@]}" ;;
  capture) run_cell h2h_capture_mm --games 75 --seed 300 --ruleset control-capture ;;
  capture_perm) run_cell h2h_capture_perm_mm --games 75 --seed 300 --ruleset control-capture "${PERM[@]}" ;;
  *)
    echo "usage: $0 [smoke|ring58|ring58_perm|capture|capture_perm]" >&2
    exit 2
    ;;
esac
