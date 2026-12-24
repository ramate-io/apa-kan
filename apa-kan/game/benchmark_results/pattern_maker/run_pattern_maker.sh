#!/usr/bin/env bash
# Pattern Maker H2H matrix (#139): 8 configs × 2 palettes × 150 games = 2,400.
# Do NOT run the full matrix from the runner PR. Smoke (--games 2) on cells
# whose flags exist on this pin (pairs, pairs_two) is the check.
#
# Frozen challenger (#135 PR #143):
#   --ruleset pattern-book --turn-mode single --pattern-book bridge,constellation,wheel
#
# Usage:
#   run_pattern_maker.sh list
#   run_pattern_maker.sh smoke              # pairs + pairs_two, --games 2
#   run_pattern_maker.sh smoke-all          # all 16 cells, --games 2 (fails loud on missing flags)
#   run_pattern_maker.sh --cells pairs,pairs_two
#   run_pattern_maker.sh --cells all        # FULL 2,400 — not for this PR
#   H2H_DRY_RUN=1 run_pattern_maker.sh --cells all
set -euo pipefail
# shellcheck disable=SC1091
source "$(cd "$(dirname "$0")" && pwd)/common.sh"
cd "$REPO"

# 8 configs × base + perm. Order matches MANIFEST.json.
ALL_CELLS=(
  pairs
  pairs_perm
  pairs_two
  pairs_two_perm
  pairs_add
  pairs_add_perm
  pairs_add_two
  pairs_add_two_perm
  hold
  hold_perm
  double
  double_perm
  book
  book_perm
  challenger
  challenger_perm
)

# Flags that exist on the #133 pin (this PR's smoke).
SMOKE_CELLS=(
  pairs
  pairs_two
)

cell_flags() {
  local cell="$1"
  case "$cell" in
    pairs) echo --ruleset pattern-pairs --turn-mode single ;;
    pairs_perm) echo --ruleset pattern-pairs --turn-mode single --mirror-palette permute ;;
    pairs_two) echo --ruleset pattern-pairs --turn-mode two-phase ;;
    pairs_two_perm) echo --ruleset pattern-pairs --turn-mode two-phase --mirror-palette permute ;;
    pairs_add) echo --ruleset pattern-pairs --turn-mode single --must-add soft ;;
    pairs_add_perm) echo --ruleset pattern-pairs --turn-mode single --must-add soft --mirror-palette permute ;;
    pairs_add_two) echo --ruleset pattern-pairs --turn-mode two-phase --must-add soft ;;
    pairs_add_two_perm) echo --ruleset pattern-pairs --turn-mode two-phase --must-add soft --mirror-palette permute ;;
    hold) echo --ruleset pattern-pairs --turn-mode single --pattern-finish hold ;;
    hold_perm) echo --ruleset pattern-pairs --turn-mode single --pattern-finish hold --mirror-palette permute ;;
    double) echo --ruleset pattern-pairs --turn-mode single --pattern-finish double ;;
    double_perm) echo --ruleset pattern-pairs --turn-mode single --pattern-finish double --mirror-palette permute ;;
    book) echo --ruleset pattern-book --turn-mode single --pattern-book crescent,twins,constellation ;;
    book_perm) echo --ruleset pattern-book --turn-mode single --pattern-book crescent,twins,constellation --mirror-palette permute ;;
    challenger) echo --ruleset pattern-book --turn-mode single --pattern-book "$CHALLENGER_BOOK" ;;
    challenger_perm) echo --ruleset pattern-book --turn-mode single --pattern-book "$CHALLENGER_BOOK" --mirror-palette permute ;;
    *) echo "unknown cell '$cell'" >&2; return 2 ;;
  esac
}

usage() {
  cat >&2 <<EOF
usage: $0 [list|smoke|smoke-all] [--cells name,name|all] [--skip-validate]
Pattern Maker cells: ${ALL_CELLS[*]}
Independent output dirs: $H2H_DIR/cells/<cell>/
Challenger book (PR #143): $CHALLENGER_BOOK
Do not run --cells all from the runner PR (2,400 games).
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
    smoke-all)
      MODE=smoke-all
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
  CELLS=("${SMOKE_CELLS[@]}")
elif [[ "$MODE" == "smoke-all" ]]; then
  H2H_GAMES=2
  CELLS=("${ALL_CELLS[@]}")
fi

if [[ ${#CELLS[@]} -eq 0 ]]; then
  usage
  echo "refusing to default to all 16 cells (2,400 games). Pass --cells or smoke." >&2
  exit 2
fi

if [[ "${CELLS[0]}" == "all" ]]; then
  CELLS=("${ALL_CELLS[@]}")
  echo "==> FULL MATRIX: ${#CELLS[@]} cells × $H2H_GAMES games × 2 pairings" >&2
fi

if [[ "$H2H_JOBS" -gt "$H2H_CPU_BUDGET" ]]; then
  H2H_JOBS="$H2H_CPU_BUDGET"
fi

h2h_build_fresh

failed=0
for cell in "${CELLS[@]}"; do
  out="$H2H_DIR/cells/$cell"
  # shellcheck disable=SC2046
  if ! h2h_pattern_run_cell "$cell" "$out" $(cell_flags "$cell"); then
    echo "FAIL run $cell" >&2
    failed=1
    continue
  fi
  if [[ "$SKIP_VALIDATE" != 1 ]]; then
    if ! h2h_pattern_validate_cell "$cell" "$out"; then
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
    "$h2h" compare --dir "$H2H_DIR/cells" --out "$H2H_DIR/COMPARE.txt" || true
    if [[ -f "$H2H_DIR/cells/pairs/games.jsonl.gz" && -f "$H2H_DIR/cells/pairs_two/games.jsonl.gz" ]]; then
      "$h2h" fingerprints \
        --log "$H2H_DIR/cells/pairs/games.jsonl.gz" \
        --against "$H2H_DIR/cells/pairs_two/games.jsonl.gz" \
        --out "$H2H_DIR/FINGERPRINTS.txt" || true
    fi
  fi
fi
