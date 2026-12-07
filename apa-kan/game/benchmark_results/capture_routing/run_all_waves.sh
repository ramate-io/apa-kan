#!/usr/bin/env bash
# Wait for the first wave (ce + ce_perm) if already running, then run f1 and f2 waves.
set -euo pipefail
dir="$(cd "$(dirname "$0")" && pwd)"
logs="$dir/logs"
mkdir -p "$logs"

wait_log() {
  local name="$1"
  local log="$logs/${name}.stdout"
  echo "waiting for $name ($(date -Iseconds))"
  while true; do
    if grep -qE "done h2h_|wrote .*${name}" "$log" 2>/dev/null; then
      if grep -q "done h2h_" "$log" 2>/dev/null || grep -q "^wrote " "$log" 2>/dev/null; then
        # finished if the wrapper printed "done" or process is gone and file exists
        :
      fi
    fi
    if grep -q "done h2h_" "$log" 2>/dev/null; then
      echo "$name finished ($(date -Iseconds))"
      return 0
    fi
    # if the jsonl exists and no bench process for this name, treat as done
    if [[ -f "$dir/${name}_placeholder" ]]; then
      :
    fi
    if ! pgrep -f "apa-kan-bench .*${name}" >/dev/null 2>&1; then
      if [[ -f "$dir/${name}.jsonl.gz" && -f "$dir/${name}.txt" ]]; then
        echo "$name process gone, artifacts present ($(date -Iseconds))"
        return 0
      fi
      # if log has an error and no artifacts, fail
      if [[ -f "$log" ]] && grep -qiE "panic|fatal|error:" "$log"; then
        # bench prints 'error:' rarely; only fail if no running and no output after start
        if ! grep -q "running 150 games" "$log"; then
          echo "$name failed to start" >&2
          return 1
        fi
      fi
    fi
    sleep 60
  done
}

start_cell() {
  local cfg="$1"
  if pgrep -f "run_cells.sh ${cfg}$" >/dev/null 2>&1; then
    echo "$cfg already running"
    return 0
  fi
  # map cfg to name
  local name
  case "$cfg" in
    ce) name=h2h_ce_mm ;;
    ce_perm) name=h2h_ce_perm_mm ;;
    cf1) name=h2h_cf1_mm ;;
    cf1_perm) name=h2h_cf1_perm_mm ;;
    cf2) name=h2h_cf2_mm ;;
    cf2_perm) name=h2h_cf2_perm_mm ;;
  esac
  if [[ -f "$dir/${name}.jsonl.gz" && -f "$dir/${name}.txt" ]] && grep -q "elapsed_sec" "$dir/${name}.txt" 2>/dev/null; then
    echo "$cfg already complete"
    return 0
  fi
  echo "starting $cfg ($(date -Iseconds))"
  nohup "$dir/run_cells.sh" "$cfg" > "$logs/${cfg}.stdout" 2>&1 &
}

wait_cfg() {
  local cfg="$1"
  local name
  case "$cfg" in
    ce) name=h2h_ce_mm ;;
    ce_perm) name=h2h_ce_perm_mm ;;
    cf1) name=h2h_cf1_mm ;;
    cf1_perm) name=h2h_cf1_perm_mm ;;
    cf2) name=h2h_cf2_mm ;;
    cf2_perm) name=h2h_cf2_perm_mm ;;
  esac
  echo "waiting for $cfg ($(date -Iseconds))"
  while true; do
    if [[ -f "$dir/${name}.txt" ]] && grep -q "elapsed_sec" "$dir/${name}.txt" 2>/dev/null; then
      echo "$cfg complete ($(date -Iseconds))"
      return 0
    fi
    if ! pgrep -f "run_cells.sh ${cfg}$" >/dev/null 2>&1 && ! pgrep -f "apa-kan-bench .*${name}" >/dev/null 2>&1; then
      if [[ -f "$dir/${name}.txt" ]] && grep -q "elapsed_sec" "$dir/${name}.txt" 2>/dev/null; then
        echo "$cfg complete after exit ($(date -Iseconds))"
        return 0
      fi
      echo "$cfg exited without results" >&2
      tail -30 "$logs/${cfg}.stdout" >&2 || true
      return 1
    fi
    sleep 60
  done
}

# Wave 1 may already be running.
wait_cfg ce
wait_cfg ce_perm
start_cell cf1
start_cell cf1_perm
wait_cfg cf1
wait_cfg cf1_perm
start_cell cf2
start_cell cf2_perm
wait_cfg cf2
wait_cfg cf2_perm
echo "ALL WAVES DONE $(date -Iseconds)" | tee "$logs/ALL_DONE"
