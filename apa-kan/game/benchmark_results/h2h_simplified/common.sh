#!/usr/bin/env bash
# Shared H2H light-package contract for issue #127.
# Sourced by run_stage1.sh and run_stage3.sh. Does not change live defaults.
#
# Light package (from #124 run_h2h.sh at 21d9975):
#   cargo build --release --no-default-features -p apa-kan --bin apa-kan-bench
#   --pairings minimax:minimax,minimax:minimax
#   --games 75 --seed 300 --same-deck on --pick search
#   --search-profile exactplay --zags on --zag-mismatch sum
#   --budget nodes:33000,iters:650 --no-depth-probe --jobs 4
# Preset next, then its overrides, then --mirror-palette permute only on the twin.
#
# The second pairing is offset by 10,000 in apa-kan-bench (bench.rs).
# Expect seeds 300–374 and 10300–10374: two seed blocks, not 75 seat swaps.

set -euo pipefail

h2h_repo_root() {
  # apa-kan/game/benchmark_results/h2h_simplified -> workspace root
  (cd "$(dirname "${BASH_SOURCE[0]}")/../../../.." && pwd)
}

REPO="${REPO:-$(h2h_repo_root)}"
H2H_DIR="${H2H_DIR:-$REPO/apa-kan/game/benchmark_results/h2h_simplified}"
LIGHT="${H2H_BUDGET:-nodes:33000,iters:650}"
H2H_SEED="${H2H_SEED:-300}"
H2H_GAMES="${H2H_GAMES:-75}"
H2H_JOBS="${H2H_JOBS:-4}"
H2H_CPU_BUDGET="${H2H_CPU_BUDGET:-$(getconf _NPROCESSORS_ONLN 2>/dev/null || nproc 2>/dev/null || echo 4)}"
H2H_REUSE_BIN="${H2H_REUSE_BIN:-0}"

h2h_common_cli() {
  # Common options. Callers append preset, overrides, then optional permute.
  printf '%s\n' \
    --pairings minimax:minimax,minimax:minimax \
    --games "$H2H_GAMES" \
    --seed "$H2H_SEED" \
    --same-deck on \
    --pick search \
    --search-profile exactplay \
    --zags on \
    --zag-mismatch sum \
    --budget "$LIGHT" \
    --no-depth-probe \
    --measure-games 0 \
    --jobs "$H2H_JOBS"
}

h2h_jobs_for_parallel_cells() {
  local n_cells="$1"
  local cpu="${H2H_CPU_BUDGET}"
  local per=$(( cpu / n_cells ))
  if [[ "$per" -lt 1 ]]; then
    per=1
  fi
  if [[ "$per" -gt "$H2H_JOBS" ]]; then
    per="$H2H_JOBS"
  fi
  echo "$per"
}

h2h_build_fresh() {
  cd "$REPO"
  if [[ "${H2H_REUSE_BIN}" == "1" && -x "${APA_KAN_BENCH:-}" ]]; then
    echo "==> reuse binary $APA_KAN_BENCH (H2H_REUSE_BIN=1)"
    return 0
  fi
  if [[ "${H2H_REUSE_BIN}" == "1" && -x "$REPO/target/release/apa-kan-bench" ]]; then
    APA_KAN_BENCH="$REPO/target/release/apa-kan-bench"
    if [[ -x "$REPO/target/release/apa-kan-h2h" ]]; then
      APA_KAN_H2H="$REPO/target/release/apa-kan-h2h"
    fi
    echo "==> reuse $APA_KAN_BENCH (H2H_REUSE_BIN=1)"
    export APA_KAN_BENCH APA_KAN_H2H
    return 0
  fi
  echo "==> $(date -Iseconds) cargo build --release --no-default-features -p apa-kan --bin apa-kan-bench"
  cargo build --release --no-default-features -p apa-kan --bin apa-kan-bench
  cargo build --release --no-default-features -p apa-kan --bin apa-kan-h2h
  APA_KAN_BENCH="$REPO/target/release/apa-kan-bench"
  APA_KAN_H2H="$REPO/target/release/apa-kan-h2h"
  export APA_KAN_BENCH APA_KAN_H2H
}

h2h_write_meta() {
  local out_dir="$1"
  shift
  mkdir -p "$out_dir"
  local sha
  sha="$(git -C "$REPO" rev-parse HEAD 2>/dev/null || echo unknown)"
  {
    echo "git_sha=$sha"
    echo "timestamp=$(date -Iseconds)"
    echo "hostname=$(hostname)"
    echo "uname=$(uname -a)"
    echo "cpu_count=${H2H_CPU_BUDGET}"
    echo "jobs=${H2H_JOBS}"
    echo "games=${H2H_GAMES}"
    echo "seed=${H2H_SEED}"
    echo "budget=$LIGHT"
    echo "build=cargo build --release --no-default-features -p apa-kan --bin apa-kan-bench"
    echo "binary=${APA_KAN_BENCH:-target/release/apa-kan-bench}"
    echo "note=No inherited control/ratchet overrides. Second pairing seeds = base+10000 (two blocks, not seat swaps)."
    printf 'cmd='
    printf '%q ' "$@"
    echo
  } >"$out_dir/run_meta.txt"
}

h2h_run_cell() {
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
    --label "h2h_simplified ${name}"
  )
  echo "==> $(date -Iseconds) $name"
  printf '    %q' "${cmd[@]}"
  echo
  h2h_write_meta "$out_dir" "${cmd[@]}"
  if [[ "${H2H_DRY_RUN:-0}" == "1" ]]; then
    echo "==> dry-run; not executing"
    return 0
  fi
  "${cmd[@]}"
  echo "==> $(date -Iseconds) done $name"
}

h2h_validate_cell() {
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
}
