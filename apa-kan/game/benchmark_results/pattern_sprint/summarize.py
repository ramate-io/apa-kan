#!/usr/bin/env python3
"""Summarize a balanced stage or the finalists across screen and confirmation."""
import argparse
from collections import Counter, defaultdict
import gzip
import json
import math
from pathlib import Path
from statistics import mean, median
import sys

from run import ALL, PALETTES, STAGES, digest, paths


def require(ok, message):
    if not ok:
        raise ValueError(message)


def read_stage(path, requested):
    manifest = json.loads((path / "manifest.json").read_text())
    cells = manifest["cells"]
    stage = manifest["stage"]
    start, target = STAGES[stage]
    require(manifest["seed"] == start and manifest["palettes"] == list(PALETTES),
            "invalid seed or palettes")
    require(cells == ALL if stage != "confirm" else len(set(cells)) == len(cells) == 2
            and set(cells) <= set(ALL), "incomplete matrix")
    seeds = range(start, start+target)
    expected = [(c, p) for c in cells for p in PALETTES]
    reports = {(c, p, s): paths(path / c / p / str(s)) for s in seeds for c, p in expected}
    complete = {key for key, files in reports.items() if all(f.exists() for f in files)}
    count = next((s-start for s in seeds if any((c, p, s) not in complete for c, p in expected)), target)
    if requested is not None:
        require(0 < requested <= count, f"requested {requested} seeds but {count} balanced")
        count = requested
    require(count > 0, f"no complete balanced seed prefix in {path}")
    print(f"{stage}  planned {len(reports)}, published {len(complete)}, "
          f"counted {count*len(expected)}, seeds {start}–{start+count-1}", file=sys.stderr)
    rows = []
    fp_by_book = {}
    for s in range(start, start+count):
        fingerprints = {}
        for c, p in expected:
            log, trace, report = reports[c, p, s]
            entry = json.loads(report.read_text())
            m = entry["metrics"]
            require((entry["cell"], entry["palette"], entry["seed"]) == (c, p, s)
                    and m["seed"] == s and entry["validated"], f"wrong recording: {report}")
            require(digest(log) == entry["sha256"] and digest(trace) == entry["trace_sha256"],
                    f"checksum mismatch: {report}")
            raw = json.loads(gzip.decompress(log.read_bytes()))
            require(raw["seed"] == s and m["turns"] == len(raw["actions"])
                    and m["winner"] == raw["end"].get("winner") and m["reason"] == raw["end"]["reason"], f"outcome mismatch: {report}")
            require(m["collections"] == [raw["p1_collection_fp"], raw["p2_collection_fp"]]
                    and m["masks"] == raw["pattern_masks_fp"], f"wrong fingerprints: {log}")
            for key, fp in zip(("P1", p), m["collections"]):
                require(fingerprints.setdefault(key, fp) == fp, f"unpaired collection: {log}")
            require(fp_by_book.setdefault(c.split("-")[0], m["masks"]) == m["masks"],
                    f"book changed: {log}")
            require(len(m["occupancy"]) == len(m["outside"]) == m["turns"]+1
                    and m["claims"] == m["answered"]+m["no_reply"]
                    and m["answered"]-m["broken"] == int(m["reason"] == "pattern_hold")
                    and bool(m["families"]) == (m["reason"] == "pattern_hold"),
                    f"invalid Hold or turn accounting: {log}")
            rows.append(dict(m, cell=c, palette=p, stage=stage,
                             play_seconds=entry["play_seconds"], replay_seconds=entry["replay_seconds"]))
    return manifest, rows


def ratio(n, d):
    return round(n/d, 5) if d else None


def wilson(wins, n):
    if not n:
        return None
    z = 1.96
    phat = wins/n
    center = phat + z*z/(2*n)
    half = z*math.sqrt((phat*(1-phat) + z*z/(4*n))/n)
    return [round((center + sign*half)/(1+z*z/n), 4) for sign in (-1, 1)]


def summarize(rows):
    def total(key):
        return sum(r[key] for r in rows)
    n = len(rows)
    w, d, l = (sum(r["winner"] == side for r in rows) for side in (1, None, 2))
    turns = sorted(r["turns"] for r in rows)
    sole = Counter(r["families"][0] for r in rows if len(r["families"]) == 1)
    hits = Counter(f for r in rows for f in r["hits"])
    multi = Counter("+".join(r["families"]) for r in rows if len(r["families"]) > 1)
    cutoff = max(2, math.ceil(sum(sole.values())/20))
    by_turn = []
    for turn in range(max(turns)+1):
        active = [r for r in rows if r["turns"] >= turn]
        by_turn.append(dict(turn=turn, n=len(active),
                            occupied=round(mean(r["occupancy"][turn] for r in active), 2),
                            outside=round(mean(r["outside"][turn] for r in active), 2)))
    locked = [r["locked"] for r in rows if r["locked"]]
    return dict(n=n, wdl=[w, d, l], p1=ratio(w, w+l), wilson95=wilson(w, w+l),
                ends=Counter(r["reason"] for r in rows),
                median_turns=median(turns), p90_turns=turns[math.ceil(n*.9)-1],
                short=sum(t <= 12 for t in turns), median_peak=median(max(r["occupancy"]) for r in rows),
                median_peak_outside=median(max(r["outside"]) for r in rows),
                claims=total("claims"), answered=total("answered"), broken=total("broken"),
                breakable=total("breakable"), no_reply=total("no_reply"),
                break_rate=ratio(total("broken"), total("answered")), hits=hits, sole=sole, multi=multi,
                cutoff=cutoff, represented=sorted(f for f in sole if sole[f] >= cutoff),
                largest_share=ratio(max(sole.values(), default=0), sum(sole.values())),
                moves_available=total("moves_available"), free_turns=total("free_turns"),
                move_rate=ratio(total("moves_available"), total("free_turns")),
                mean_move_options=ratio(total("move_options"), total("free_turns")),
                unsupported_rate=ratio(total("unsupported"), total("owned")), moves_played=total("moves_played"),
                lockout_add=Counter(e["add"] for e in locked),
                lockout_pieces=sum((Counter(e["move"]) for e in locked), Counter()),
                shared_positions=total("shared_positions"), shared_cores=total("shared_cores"),
                legal_shared_positions=total("legal_shared_positions"), legal_shared_cores=total("legal_shared_cores"),
                captures=total("captures"), self_captures=total("self_captures"),
                max_no_removal=max(r["max_no_removal"] for r in rows),
                repeated_starts=total("repeated_starts"), turns=sum(turns), nodes=total("nodes"),
                depth_zero=total("depth_zero"), depth=ratio(total("depth_sum"), sum(turns)),
                truncated=total("truncated"), play_seconds=round(total("play_seconds"), 3),
                replay_seconds=round(total("replay_seconds"), 3), by_turn=by_turn)


def pct(x):
    return "—" if x is None else f"{100*x:.1f}%"


def tables(rows):
    grouped = defaultdict(list)
    for row in rows:
        for palette in [row["palette"], "both"]:
            grouped[row["cell"], palette].append(row)
    print("| Game | Palette | n | W-D-L | P1 (95% Wilson) | Hold | Lock | Material | Rep | Cap | Turns med/p90 | ≤12 | Peak/out | Broken/answered | No reply | MOVE | Top share | Families |")
    print("|" + "---|"*18)
    data = {}
    for (c, p), group in sorted(grouped.items()):
        m = summarize(group)
        data[f"{c}/{p}"] = m
        end = m["ends"]
        bounds = "–".join(map(pct, m["wilson95"])) if m["wilson95"] else "—"
        cells = [c, p, m["n"], "-".join(map(str, m["wdl"])), f"{pct(m['p1'])} ({bounds})",
                 end["pattern_hold"], end["locked_out"], end["elimination"], end["repetition"], end["turn_limit"],
                 f"{m['median_turns']}/{m['p90_turns']}", m["short"], f"{m['median_peak']}/{m['median_peak_outside']}",
                 f"{m['broken']}/{m['answered']}", m["no_reply"], pct(m["move_rate"]),
                 pct(m["largest_share"]), len(m["represented"])]
        print("| " + " | ".join(map(str, cells)) + " |")
    return data


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("stage", type=Path)
    parser.add_argument("confirmation", type=Path, nargs="?")
    parser.add_argument("--games", type=int, help="balanced seed count for first stage")
    parser.add_argument("--fresh-games", type=int, help="balanced seed count for second stage")
    parser.add_argument("--json", type=Path)
    args = parser.parse_args()
    manifest, rows = read_stage(args.stage, args.games)
    data = {manifest["stage"]: tables(rows)}
    if args.confirmation:
        second, fresh = read_stage(args.confirmation, args.fresh_games)
        require((manifest["stage"], second["stage"]) == ("screen", "confirm")
                and all(manifest[k] == second[k] for k in ("engine", "binaries", "protocol")),
                "cannot pool these stages")
        print("\n### Fresh confirmation\n")
        data["confirm"] = tables(fresh)
        print("\n### Finalists, cumulative\n")
        data["cumulative"] = tables([r for r in rows if r["cell"] in second["cells"]] + fresh)
    if args.json:
        args.json.write_text(json.dumps(data, indent=2, sort_keys=True) + "\n")


if __name__ == "__main__":
    main()
