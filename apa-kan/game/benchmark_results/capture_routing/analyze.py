#!/usr/bin/env python3
"""Summarize capture-routing benchmark JSONL logs (dest, self-caps, recover)."""
from __future__ import annotations

import gzip
import json
import math
import sys
from collections import Counter, defaultdict
from pathlib import Path


def load(path: Path):
    with gzip.open(path, "rt") as f:
        return [json.loads(line) for line in f if line.strip()]


def median(xs):
    xs = sorted(xs)
    n = len(xs)
    if n == 0:
        return None
    if n % 2:
        return xs[n // 2]
    return (xs[n // 2 - 1] + xs[n // 2]) / 2


def infer_mark(dest: str, is_self: bool, routing: str) -> str:
    """Infer acting mark from dest under a known routing table (log mark is often missing)."""
    # shared (capture-d)
    if routing in ("shared", "d", "capture-d", ""):
        if is_self and dest == "hand":
            return "triangle"
        if is_self and dest == "shared_graveyard":
            return "dot"
        if (not is_self) and dest == "shared_graveyard":
            return "triangle"
        if (not is_self) and dest == "hand":
            return "dot"
    if routing in ("e", "capture-e"):
        if is_self and dest == "shared_graveyard":
            return "triangle"
        if is_self and dest == "discard":
            return "dot"
        if (not is_self) and dest == "discard":
            return "triangle"
        if (not is_self) and dest == "shared_graveyard":
            return "dot"
    if routing in ("f1", "capture-f1"):
        if is_self and dest == "discard":
            return "self"  # mark unknown
        if (not is_self) and dest == "shared_graveyard":
            return "triangle"
        if (not is_self) and dest == "discard":
            return "dot"
    if routing in ("f2", "capture-f2"):
        if is_self and dest == "discard":
            return "self"
        if (not is_self) and dest == "discard":
            return "triangle"
        if (not is_self) and dest == "shared_graveyard":
            return "dot"
    return "?"


def last_gy(game):
    for a in reversed(game["actions"]):
        if "p1_graveyard" in a and a["p1_graveyard"] is not None:
            return a["p1_graveyard"], a.get("p2_graveyard")
    return None, None


def analyze(path: Path, routing: str | None = None):
    games = load(path)
    if routing is None:
        routing = (games[0]["rules"].get("mark_capture_routing") if games else "") or ""
    dest_by = Counter()
    dest_only = Counter()
    self_caps, opp_caps, recovers, turns = [], [], [], []
    lockout_turns, early40, early60 = [], 0, 0
    ends, wdl = Counter(), Counter()
    end_hands, end_gy = [], []
    scores = []
    action_kinds = Counter()
    waiting = Counter()  # kinds when no capture this action? skip
    for g in games:
        sc = oc = rec = 0
        for a in g["actions"]:
            action_kinds[a["kind"]] += 1
            if a["kind"] == "RECOVER":
                rec += 1
            mover = a["player"]
            for c in a.get("captures") or []:
                is_self = c["owner"] == mover
                dest = c["dest"]
                mark = infer_mark(dest, is_self, routing)
                dest_by[(mark, "self" if is_self else "opp", dest)] += 1
                dest_only[dest] += 1
                if is_self:
                    sc += 1
                else:
                    oc += 1
        self_caps.append(sc)
        opp_caps.append(oc)
        recovers.append(rec)
        turns.append(g["turns"])
        fs = g["final_state"]
        end_hands.append((len(fs.get("p1_bench") or []), len(fs.get("p2_bench") or [])))
        end_gy.append(last_gy(g))
        end = g["end"]
        ends[end.get("reason", "?")] += 1
        scores.append((end.get("p1_score", 0), end.get("p2_score", 0)))
        if end.get("status") == "won":
            w = end.get("winner")
            wdl["P1" if w == 1 else "P2"] += 1
            if end.get("reason") == "locked_out":
                lockout_turns.append(g["turns"])
                if g["turns"] < 40:
                    early40 += 1
                if g["turns"] < 60:
                    early60 += 1
        else:
            wdl["D"] += 1
    n = len(games)
    total = sum(dest_only.values()) or 1
    p1 = wdl.get("P1", 0)
    d = wdl.get("D", 0)
    p2 = wdl.get("P2", 0)
    return {
        "path": str(path),
        "n": n,
        "routing": routing,
        "wdl": f"{p1}-{d}-{p2}",
        "p1": p1,
        "draws": d,
        "p2": p2,
        "turns_med": median(turns),
        "turns_mean": sum(turns) / n if n else 0,
        "lockouts": len(lockout_turns),
        "lockout_med": median(lockout_turns),
        "lockout_lt40": early40,
        "lockout_lt60": early60,
        "ends": dict(ends),
        "self_mean": sum(self_caps) / n if n else 0,
        "self_med": median(self_caps),
        "opp_mean": sum(opp_caps) / n if n else 0,
        "recover_mean": sum(recovers) / n if n else 0,
        "hand_p1_mean": sum(h[0] for h in end_hands) / n if n else 0,
        "hand_p2_mean": sum(h[1] for h in end_hands) / n if n else 0,
        "gy_end_mean": sum((g[0] or 0) for g in end_gy) / n if n else 0,
        "dest": dict(dest_only),
        "dest_by": {f"{k[0]}/{k[1]}->{k[2]}": v for k, v in dest_by.most_common()},
        "hand_frac": dest_only.get("hand", 0) / total,
        "gy_frac": dest_only.get("shared_graveyard", 0) / total,
        "discard_frac": dest_only.get("discard", 0) / total,
        "score_p1_mean": sum(s[0] or 0 for s in scores) / n if n else 0,
        "score_p2_mean": sum(s[1] or 0 for s in scores) / n if n else 0,
    }


def fmt(rep):
    lines = []
    lines.append(f"## {Path(rep['path']).name}  n={rep['n']}  routing={rep['routing']}")
    lines.append(
        f"P1 W-D-L {rep['wdl']}  turns med {rep['turns_med']}  "
        f"lockouts {rep['lockouts']} (med {rep['lockout_med']}, "
        f"<{40}: {rep['lockout_lt40']}, <{60}: {rep['lockout_lt60']})  "
        f"ends {rep['ends']}"
    )
    lines.append(
        f"self-caps/g {rep['self_mean']:.2f} (med {rep['self_med']})  "
        f"opp-caps/g {rep['opp_mean']:.2f}  RECOVER/g {rep['recover_mean']:.2f}  "
        f"end hands P1/P2 {rep['hand_p1_mean']:.2f}/{rep['hand_p2_mean']:.2f}  "
        f"end shared gy {rep['gy_end_mean']:.2f}  "
        f"mean score {rep['score_p1_mean']:.2f}-{rep['score_p2_mean']:.2f}"
    )
    dest = rep["dest"]
    total = sum(dest.values()) or 1
    parts = [f"{k} {v} ({v/total:.1%})" for k, v in sorted(dest.items(), key=lambda kv: -kv[1])]
    lines.append("dest: " + ", ".join(parts))
    lines.append("by inferred mark/victim/dest: " + ", ".join(f"{k} {v}" for k, v in rep["dest_by"].items()))
    return "\n".join(lines)


def main(argv):
    if len(argv) < 2:
        print("usage: analyze.py <file.jsonl.gz> [routing] ...", file=sys.stderr)
        sys.exit(2)
    args = argv[1:]
    i = 0
    while i < len(args):
        path = Path(args[i])
        routing = None
        if i + 1 < len(args) and not args[i + 1].endswith(".gz") and not args[i + 1].endswith(".jsonl"):
            routing = args[i + 1]
            i += 2
        else:
            i += 1
        print(fmt(analyze(path, routing)))
        print()


if __name__ == "__main__":
    main(sys.argv)
