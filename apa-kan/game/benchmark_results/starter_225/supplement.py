"""Small, exploratory checks referenced in the discussion. Run from this directory."""

from collections import Counter, defaultdict
import csv
from gzip import open as gzopen
import json
from pathlib import Path
from statistics import median

from analyze import jackknife

games = list(map(json.loads, gzopen("results/games.jsonl.gz")))
assert len(games) == 1200


def show(title, groups):
    values = jackknife(groups, "win", "total")[:3]
    print(title, *[round(v, 3) for v in values])


arms = defaultdict(lambda: defaultdict(Counter))
for size in (27, 54):
    for profile in ("natural", "asymmetric"):
        condition = f"{size}.{profile}"
        counts = Counter()
        for g in games:
            if g["condition"] != condition:
                continue
            s = g["spec"]
            i = s["pair"]
            seat = 1 + s["order"].index("AB"[i % 2])
            win = int(g["winner"] == seat)
            counts[seat] += win
            arms[condition][i].update(win=win, total=1)
        pairs = arms[condition]
        assert len(pairs) == 40 and all(v["total"] == 2 for v in pairs.values())
        print(condition, "designated wins by seat", dict(counts),
              "pairs winning twice", sum(v["win"] == 2 for v in pairs.values()))
        show("designated win %", [(1, pairs)])
show("change at 27 minus change at 54 (pp)", [
    (1, arms["27.asymmetric"]), (-1, arms["27.natural"]),
    (-1, arms["54.asymmetric"]), (1, arms["54.natural"]),
])

for c in ("27.natural", "54.natural", "Remove", "Flip", "Neither"):
    peaks = [g["peak"] for g in games if g["condition"] == c]
    print(c, "peak >=18, >=20, max", sum(p >= 18 for p in peaks),
          sum(p >= 20 for p in peaks), max(peaks))

for choice in ("both_same", "clean_cap_gain", "clean_cap_gain_same", "clean_same"):
    counts = Counter()
    for r in csv.DictReader(open("results/choices.csv")):
        if r["phase"] == "all" and r["choice"] == choice and "." in r["condition"]:
            counts.update({k: int(r[k]) for k in (
                "starts", "clean_capture", "clean_flip", "other", "neither", "hit_capture", "hit_gain"
            )})
    print("all composition games", choice, dict(counts))

for stage in ("pilot", "score"):
    root = Path("archive") / stage
    effort = list(map(json.loads, open(root / "effort.jsonl")))
    for n in (27, 54):
        subset = [d for d in effort if d["spec"]["size"] == n]
        assert all(d["pools"] == [n, n, n-7, n-7] for d in subset)
        totals = {k: sum(d[k] for d in subset)
                  for k in ("substitutions", "rollout_calls", "rollout_samples")}
        print(stage, n, len(subset), totals)
    print("diagnostics", {k: sum(d["diagnostics"][k] for d in effort)
                          for k in effort[0]["diagnostics"] if k not in ("p1", "p2")})
    times = list(map(json.loads, open(root / "timing.jsonl")))
    for kind in ("draft", "game"):
        secs = [row["seconds"] for row in times
                if row["id"].endswith("draft") == (kind == "draft")]
        print(stage, kind, "n, median and max seconds", len(secs), median(secs), max(secs))
    tails = [v for row in map(json.loads, open(root / "records.jsonl"))
             if "-54-" in row["id"] for v in row["late"]]
    print(stage, "54-seat drafts, with tail picks, total, min, max",
          len(tails), sum(v > 0 for v in tails), sum(tails), min(tails), max(tails))

# One flat row per game and seat for pair-level inspection without loading the histories.
fields = ["id", "condition", "winner", "reason", "turns", "peak", "first_geo", "first"]
tags = ["pair", "order", "size", "profile"]
metrics = (
    "won unresolved decisions offer_capture play_capture offer_clean_capture play_clean_capture "
    "offer_gain play_gain play_mutual play_own_only enemy friendly gained lost "
    "against_decisions against_enemy against_gained RECOVER_play_all "
    "eleven_replaced eleven_cost eleven_normal_single eleven_tail"
).split()
metrics += [
    stage + "_" + ring
    for stage in ("deck", "seven", "eleven", "static11", "deployed")
    for ring in ("bead", "braid", "zag", "normal")
]
with open("results/seats.csv", "w", newline="") as f:
    writer = csv.writer(f, lineterminator="\n")
    writer.writerow(fields + tags + ["seat", "account"] + metrics)
    for g in games:
        s = g["spec"]
        for seat, account in enumerate(s["order"], 1):
            side = g["sides"][str(seat)]
            writer.writerow([g[k] for k in fields] + [s[k] for k in tags] +
                            [seat, account] + [side.get(k, 0) for k in metrics])
