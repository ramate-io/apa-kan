#!/usr/bin/env python3
"""Summarize spawn-exit benchmark JSONL logs."""
from __future__ import annotations

import gzip
import json
import sys
from collections import Counter
from pathlib import Path


def load(path: Path):
    opener = gzip.open if str(path).endswith(".gz") else open
    with opener(path, "rt") as f:
        return [json.loads(line) for line in f if line.strip()]


def median(xs):
    xs = sorted(xs)
    n = len(xs)
    if n == 0:
        return None
    if n % 2:
        return xs[n // 2]
    return (xs[n // 2 - 1] + xs[n // 2]) / 2


def analyze(path: Path):
    games = load(path)
    wdl = Counter()
    ends = Counter()
    turns, self_caps, opp_caps, recovers, evacuates = [], [], [], [], []
    action_kinds = Counter()
    for g in games:
        st = g.get("end") or g.get("status") or {}
        if isinstance(st, str):
            st = {"status": st}
        winner = st.get("winner")
        reason = st.get("reason") or g.get("end_reason") or "?"
        if winner == 1:
            wdl["p1"] += 1
        elif winner == 2:
            wdl["p2"] += 1
        else:
            wdl["d"] += 1
        ends[reason] += 1
        turns.append(g.get("turns") or len(g.get("actions") or []))
        sc = oc = rec = ev = 0
        for a in g.get("actions") or []:
            kind = a.get("kind")
            action_kinds[kind] += 1
            if kind == "RECOVER":
                rec += 1
            if kind == "EVACUATE":
                ev += 1
            mover = a.get("player")
            for c in a.get("captures") or []:
                if c.get("owner") == mover:
                    sc += 1
                else:
                    oc += 1
        self_caps.append(sc)
        opp_caps.append(oc)
        recovers.append(rec)
        evacuates.append(ev)
    n = max(len(games), 1)
    print(f"file {path}  games={len(games)}")
    print(
        f"  P1 W-D-L {wdl['p1']}-{wdl['d']}-{wdl['p2']}"
        f"  turns med={median(turns)} mean={sum(turns)/n:.2f}"
    )
    print(f"  ends {dict(ends)}")
    print(
        f"  opp-caps/g={sum(opp_caps)/n:.2f}  self-caps/g={sum(self_caps)/n:.2f}"
        f"  RECOVER/g={sum(recovers)/n:.2f}  EVACUATE/g={sum(evacuates)/n:.2f}"
        f"  EVACUATE total={sum(evacuates)}"
    )
    print(f"  actions {dict(action_kinds)}")


def main():
    paths = [Path(p) for p in sys.argv[1:]]
    if not paths:
        root = Path(__file__).resolve().parent
        paths = sorted(root.glob("h2h_*.jsonl.gz"))
    if not paths:
        print("no logs", file=sys.stderr)
        sys.exit(1)
    for p in paths:
        analyze(p)


if __name__ == "__main__":
    main()
