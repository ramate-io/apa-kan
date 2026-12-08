#!/usr/bin/env bash
# Light 150-game package: capture-forced-add vs capture-e baseline.
# Liam-standard: release, --no-default-features, nodes:33000,iters:650,
# exactplay, zag-mismatch sum, 75 deals × 2 seats, color-permuted twins.
set -euo pipefail
repo="$(cd "$(dirname "$0")/../../../.." && pwd)"
cd "$repo"
out="apa-kan/game/benchmark_results/capture_forced_add"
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
    --label "capture_forced_add ${name}"
  echo "==> $(date -Iseconds) done $name"
}

cfg="${1:-}"
case "$cfg" in
  smoke)
    run_cell smoke_capture_mm --ruleset capture --games 2 --seed 1
    run_cell smoke_forced_add_mm --ruleset capture-forced-add --games 2 --seed 1
    ;;
  capture)
    run_cell h2h_capture_mm --ruleset capture --games 75 --seed 300
    ;;
  capture_perm)
    run_cell h2h_capture_perm_mm --ruleset capture --mirror-palette permute --games 75 --seed 300
    ;;
  forced_add)
    run_cell h2h_forced_add_mm --ruleset capture-forced-add --games 75 --seed 300
    ;;
  forced_add_perm)
    run_cell h2h_forced_add_perm_mm --ruleset capture-forced-add --mirror-palette permute --games 75 --seed 300
    ;;
  all)
    "$0" capture
    "$0" capture_perm
    "$0" forced_add
    "$0" forced_add_perm
    ;;
  *)
    echo "usage: $0 [smoke|capture|capture_perm|forced_add|forced_add_perm|all]" >&2
    exit 2
    ;;
esac
