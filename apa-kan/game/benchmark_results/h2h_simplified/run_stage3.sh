#!/usr/bin/env bash
# Stage 3 of #127: objectives × turn mode × palette. 16 cells.
# 2,100 new games if both Stage 1 simple reference cells are reused.
#
# Matrix: capture-simple, extinction, clean-capture, clean-breakthrough
#         × single | two-phase × base | perm
#
# Reuse Stage 1 simple/simple_perm only when `apa-kan-h2h reuse-check` PASSes
# (same rules, deals, agent settings, sampled action-for-action replay).
#
# Usage:
#   run_stage3.sh list
#   run_stage3.sh --cells capture-simple_single,extinction_two-phase_perm
#   run_stage3.sh --cells all
#   run_stage3.sh --reuse-stage1-simple "$H2H_DIR/stage1"
#   H2H_DRY_RUN=1 run_stage3.sh --cells all
set -euo pipefail
# shellcheck disable=SC1091
source "$(cd "$(dirname "$0")" && pwd)/common.sh"
cd "$REPO"

PRESETS=(capture-simple extinction clean-capture clean-breakthrough)
TURNS=(single two-phase)

ALL_CELLS=()
for p in "${PRESETS[@]}"; do
  for t in "${TURNS[@]}"; do
    ALL_CELLS+=("${p}_${t}" "${p}_${t}_perm")
  done
done

cell_flags() {
  local cell="$1"
  local perm=0
  local base="$cell"
  if [[ "$cell" == *_perm ]]; then
    perm=1
    base="${cell%_perm}"
  fi
  local preset="${base%_*}"
  local turn="${base##*_}"
  if [[ "$turn" != "single" && "$turn" != "two-phase" ]]; then
    echo "cannot parse cell '$cell' (expected <preset>_<single|two-phase>[_perm])" >&2
    return 2
  fi
  if [[ "$perm" == 1 ]]; then
    echo --ruleset "$preset" --turn-mode "$turn" --mirror-palette permute
  else
    echo --ruleset "$preset" --turn-mode "$turn"
  fi
}

usage() {
  cat >&2 <<EOF
usage: $0 [list] [--cells name,name|all] [--reuse-stage1-simple DIR] [--skip-validate]
Stage 3 cells: ${ALL_CELLS[*]}
Independent output dirs: $H2H_DIR/stage3/<cell>/
EOF
}

CELLS=()
SKIP_VALIDATE=0
STAGE1_DIR=""
while [[ $# -gt 0 ]]; do
  case "$1" in
    list)
      printf '%s\n' "${ALL_CELLS[@]}"
      exit 0
      ;;
    --cells)
      shift
      IFS=',' read -r -a CELLS <<<"${1:-}"
      shift || true
      ;;
    --reuse-stage1-simple)
      shift
      STAGE1_DIR="${1:-}"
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

if [[ ${#CELLS[@]} -eq 0 || "${CELLS[0]}" == "all" ]]; then
  CELLS=("${ALL_CELLS[@]}")
fi

if [[ "$H2H_JOBS" -gt "$H2H_CPU_BUDGET" ]]; then
  H2H_JOBS="$H2H_CPU_BUDGET"
fi

h2h_build_fresh
h2h="${APA_KAN_H2H:-$REPO/target/release/apa-kan-h2h}"

try_reuse() {
  local cell="$1"
  local out="$2"
  [[ -n "$STAGE1_DIR" ]] || return 1
  local src=""
  case "$cell" in
    capture-simple_single) src="$STAGE1_DIR/simple" ;;
    capture-simple_single_perm) src="$STAGE1_DIR/simple_perm" ;;
    *) return 1 ;;
  esac
  if [[ ! -f "$src/games.jsonl.gz" ]]; then
    echo "==> no Stage 1 log at $src/games.jsonl.gz; will rerun $cell"
    return 1
  fi
  mkdir -p "$out"
  if [[ "${H2H_DRY_RUN:-0}" == "1" ]]; then
    echo "==> dry-run reuse-check $src -> $out"
    return 0
  fi
  if "$h2h" reuse-check --stage1 "$src/games.jsonl.gz" --out "$out/reuse_check.txt"; then
    cp -a "$src/games.jsonl.gz" "$out/games.jsonl.gz"
    cp -a "$src/summary.txt" "$out/summary.txt" 2>/dev/null || true
    echo "reused Stage 1 $src for $cell after eligible_stage1_simple PASS" >"$out/REUSED.txt"
    echo "==> reused Stage 1 $src for $cell"
    return 0
  fi
  echo "==> reuse-check failed for $cell; will rerun"
  return 1
}

failed=0
for cell in "${CELLS[@]}"; do
  out="$H2H_DIR/stage3/$cell"
  if try_reuse "$cell" "$out"; then
    if [[ "$SKIP_VALIDATE" != 1 && "${H2H_DRY_RUN:-0}" != 1 ]]; then
      h2h_validate_cell "$cell" "$out" || failed=1
    fi
    continue
  fi
  # shellcheck disable=SC2046
  if ! h2h_run_cell "$cell" "$out" $(cell_flags "$cell"); then
    echo "FAIL run $cell (requires #128–#131 flags on the pinned build)" >&2
    failed=1
    continue
  fi
  if [[ "$SKIP_VALIDATE" != 1 ]]; then
    h2h_validate_cell "$cell" "$out" || failed=1
  fi
done

if [[ "$failed" != 0 ]]; then
  exit 1
fi

if [[ ${#CELLS[@]} -gt 1 && "${H2H_DRY_RUN:-0}" != 1 && -x "$h2h" ]]; then
  "$h2h" compare --dir "$H2H_DIR/stage3" --out "$H2H_DIR/stage3/COMPARE.txt" || true
fi
