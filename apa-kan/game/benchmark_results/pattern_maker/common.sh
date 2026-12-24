#!/usr/bin/env bash
# Pattern Maker H2H light-package wrapper (#139).
# Sources the Stage 1 common.sh from h2h_simplified so the budget, seed
# schedule, and build contract stay identical. Does not change live defaults
# and does not touch h2h_simplified/stage1/ outputs.
set -euo pipefail

PATTERN_MAKER_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck disable=SC1091
source "$PATTERN_MAKER_DIR/../h2h_simplified/common.sh"

# Re-point the cell tree. REPO / LIGHT / H2H_SEED / H2H_GAMES stay from parent.
H2H_DIR="${PATTERN_H2H_DIR:-$PATTERN_MAKER_DIR}"
CHALLENGER_BOOK="${CHALLENGER_BOOK:-bridge,constellation,wheel}"
CHALLENGER_CATALOG="${CHALLENGER_CATALOG:-pattern-book-134-v1}"

h2h_pattern_validate_cell() {
  local name="$1"
  local out_dir="$2"
  local h2h="${APA_KAN_H2H:-$REPO/target/release/apa-kan-h2h}"
  if [[ "${H2H_DRY_RUN:-0}" == "1" ]]; then
    return 0
  fi
  if [[ ! -x "$h2h" ]]; then
    cargo build --release --no-default-features -p apa-kan --bin apa-kan-h2h
    h2h="$REPO/target/release/apa-kan-h2h"
  fi
  "$h2h" validate \
    --log "$out_dir/games.jsonl.gz" \
    --cell "$name" \
    --games "$H2H_GAMES" \
    --seed "$H2H_SEED" \
    --pairings 2 \
    --out "$out_dir/validate.txt"
  "$h2h" summary \
    --log "$out_dir/games.jsonl.gz" \
    --cell "$name" \
    --out "$out_dir/metrics.txt"
  "$h2h" summary \
    --log "$out_dir/games.jsonl.gz" \
    --cell "$name" --block 0 \
    --games "$H2H_GAMES" --seed "$H2H_SEED" --pairings 2 \
    --out "$out_dir/block_300.txt"
  "$h2h" summary \
    --log "$out_dir/games.jsonl.gz" \
    --cell "$name" --block 1 \
    --games "$H2H_GAMES" --seed "$H2H_SEED" --pairings 2 \
    --out "$out_dir/block_10300.txt"
  "$h2h" pattern \
    --log "$out_dir/games.jsonl.gz" \
    --cell "$name" \
    --games "$H2H_GAMES" --seed "$H2H_SEED" --pairings 2 \
    --out "$out_dir/pattern.txt"
  "$h2h" forks \
    --log "$out_dir/games.jsonl.gz" \
    --cell "$name" \
    --games "$H2H_GAMES" --seed "$H2H_SEED" --pairings 2 \
    --per-block 5 \
    --out "$out_dir/forks.txt"
}

h2h_pattern_run_cell() {
  local name="$1"
  local out_dir="$2"
  shift 2
  mkdir -p "$out_dir"
  local bin="${APA_KAN_BENCH:-$REPO/target/release/apa-kan-bench}"
  if [[ ! -x "$bin" ]]; then
    echo "missing bench binary $bin (run h2h_build_fresh)" >&2
    return 1
  fi
  local -a cmd=(
    "$bin"
    $(h2h_common_cli)
    "$@"
    --out "$out_dir/summary.txt"
    --record "$out_dir/record.txt"
    --games-log "$out_dir/games.jsonl.gz"
    --label "pattern_maker ${name}"
  )
  echo "==> $(date -Iseconds) $name"
  printf '    %q' "${cmd[@]}"
  echo
  h2h_write_meta "$out_dir" "${cmd[@]}"
  {
    echo "challenger_book=$CHALLENGER_BOOK"
    echo "challenger_catalog=$CHALLENGER_CATALOG"
    echo "challenger_source=PR #143 / issue #135"
    echo "matrix=8 configs x 2 palettes x 150 games = 2400 (not run from the runner PR)"
  } >>"$out_dir/run_meta.txt"
  if [[ "${H2H_DRY_RUN:-0}" == "1" ]]; then
    echo "==> dry-run; not executing"
    return 0
  fi
  "${cmd[@]}"
  echo "==> $(date -Iseconds) done $name"
}
