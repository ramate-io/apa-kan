#!/usr/bin/env bash
# Stage 1 of #127: Capture E simplifications, 4 treatments × base/perm.
# 8 cells × 150 games = 1,200. Do not run the full matrix from this PR;
# smoke (--games 2) is the CI/dev check on current main (legacy only).
#
# Treatments (preset, then overrides, then permute only on the twin):
#   legacy  --ruleset capture-e
#   edge    --ruleset capture-e --channel-mode extremum          (#125)
#   deck    --ruleset capture-e --bench-color-ring-cap 5 --bench-ring-cap 17  (#126)
#   simple  --ruleset capture-simple                             (#125+#126)
#
# Usage:
#   run_stage1.sh list
#   run_stage1.sh smoke                         # 4 games on capture-e base+perm
#   run_stage1.sh --cells legacy,legacy_perm    # one worker
#   run_stage1.sh --cells all                   # 8 cells sequentially
#   H2H_JOBS=4 H2H_CPU_BUDGET=16 run_stage1.sh --cells edge,deck
#   H2H_DRY_RUN=1 run_stage1.sh --cells all
#   H2H_GAMES=2 run_stage1.sh --cells legacy    # tiny local check
set -euo pipefail
# shellcheck disable=SC1091
source "$(cd "$(dirname "$0")" && pwd)/common.sh"
cd "$REPO"

ALL_CELLS=(
  legacy
  legacy_perm
  edge
  edge_perm
  deck
  deck_perm
  simple
  simple_perm
)

cell_flags() {
  local cell="$1"
  case "$cell" in
    legacy) echo --ruleset capture-e ;;
    legacy_perm) echo --ruleset capture-e --mirror-palette permute ;;
    edge) echo --ruleset capture-e --channel-mode extremum ;;
    edge_perm) echo --ruleset capture-e --channel-mode extremum --mirror-palette permute ;;
    deck) echo --ruleset capture-e --bench-color-ring-cap 5 --bench-ring-cap 17 ;;
    deck_perm) echo --ruleset capture-e --bench-color-ring-cap 5 --bench-ring-cap 17 --mirror-palette permute ;;
    simple) echo --ruleset capture-simple ;;
    simple_perm) echo --ruleset capture-simple --mirror-palette permute ;;
    *) echo "unknown cell '$cell'" >&2; return 2 ;;
  esac
}

usage() {
  cat >&2 <<EOF
usage: $0 [list|smoke] [--cells name,name|all] [--skip-validate]
Stage 1 cells: ${ALL_CELLS[*]}
Independent output dirs: $H2H_DIR/stage1/<cell>/
EOF
}

CELLS=()
SKIP_VALIDATE=0
MODE=run
while [[ $# -gt 0 ]]; do
  case "$1" in
    list)
      printf '%s\n' "${ALL_CELLS[@]}"
      exit 0
      ;;
    smoke)
      MODE=smoke
      shift
      ;;
    --cells)
      shift
      IFS=',' read -r -a CELLS <<<"${1:-}"
      shift || true
      ;;
    --skip-validate)
      SKIP_VALIDATE=1
      shift
      ;;
    -h|--help)
      usage
      exit 0
      ;;
    *)
      usage
      exit 2
      ;;
  esac
done

if [[ "$MODE" == "smoke" ]]; then
  H2H_GAMES=2
  CELLS=(legacy legacy_perm)
fi

if [[ ${#CELLS[@]} -eq 0 || "${CELLS[0]}" == "all" ]]; then
  CELLS=("${ALL_CELLS[@]}")
fi

if [[ "$H2H_JOBS" -gt "$H2H_CPU_BUDGET" ]]; then
  H2H_JOBS="$H2H_CPU_BUDGET"
fi

h2h_build_fresh

failed=0
for cell in "${CELLS[@]}"; do
  out="$H2H_DIR/stage1/$cell"
  # shellcheck disable=SC2046
  if ! h2h_run_cell "$cell" "$out" $(cell_flags "$cell"); then
    echo "FAIL run $cell (on current main only legacy exists until #125/#126 land)" >&2
    failed=1
    continue
  fi
  if [[ "$SKIP_VALIDATE" != 1 ]]; then
    if ! h2h_validate_cell "$cell" "$out"; then
      echo "FAIL validate $cell" >&2
      failed=1
    fi
  fi
done

if [[ "$failed" != 0 ]]; then
  exit 1
fi

if [[ ${#CELLS[@]} -gt 1 && "${H2H_DRY_RUN:-0}" != 1 ]]; then
  h2h="${APA_KAN_H2H:-$REPO/target/release/apa-kan-h2h}"
  if [[ -x "$h2h" ]]; then
    "$h2h" compare --dir "$H2H_DIR/stage1" --out "$H2H_DIR/stage1/COMPARE.txt" || true
  fi
fi
