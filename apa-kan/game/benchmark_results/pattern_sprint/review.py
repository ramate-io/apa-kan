"""One row per validated game for selecting and counting trace examples."""
import gzip
import json
import sys
from pathlib import Path


def redirects(turns, i):
    # Look only at this player's next four turns after a broken Hold.
    old = turns[i - 1]["armed"]
    families = {m["family"] for m in old}
    for j in range(i + 1, min(i + 8, len(turns) - 1), 2):
        for new in turns[j]["armed"]:
            if new["family"] in families or not turns[j + 1]["reply"]:
                continue
            overlap = max(len(set(new["nodes"]) & set(m["nodes"])) for m in old)
            if overlap >= 2:
                yield [i, j + 1, new["family"], overlap, turns[j + 1]["reply"]]


def review(path):
    meta = json.loads(path.read_text())
    trace = path.with_name(str(meta["seed"]) + ".trace.jsonl.gz")
    with gzip.open(trace, "rt") as f:
        turns = [json.loads(line) for line in f]
    m = meta["metrics"]
    assert [t["turn"] for t in turns] == list(range(1, m["turns"] + 1))
    result = {k: meta[k] for k in ("cell", "palette", "seed")}
    result.update(turns=len(turns), end=m["reason"], winner=m["winner"],
                  repeated=m["repeated_starts"], peak=max(m["occupancy"]))
    quiet = longest = last = 0
    forced, reversals, switches, forks, multiple, stranded = [], [], [], [], [], []
    trades = [int(bool(t["captures"])) for t in turns]
    for i, t in enumerate(turns):
        if any(core["witnesses"] for core in t["cores"]):
            forks.append(i + 1)
        if t["reply"]:
            if t["breaks"] == 1:
                forced.append(i + 1)
            if len(turns[i - 1]["armed"]) > 1:
                multiple.append(i + 1)
            if t["reply"] == "broken":
                if t["armed"]:
                    reversals.append(i + 1)
                options = list(redirects(turns, i))
                if options:
                    switches.append(max(options, key=lambda x: (x[-1] == "held", x[3])))
        if t["unsupported"] and not t["moves"] and not t["forced"]:
            stranded.append(i + 1)
        if (t["action"].startswith(("Move ", "Swap ")) and not t["captures"]
                and not t["flips"] and not t["armed"] and not t["reply"]):
            quiet += 1
            if quiet > longest:
                longest, last = quiet, i + 1
        else:
            quiet = 0
    trade, start = max((sum(trades[i:i+12]), i + 1) for i in range(max(1, len(turns)-11)))
    return dict(result, forks=forks, redirects=switches, forced=forced, multi=multiple,
                reversals=reversals, stranded=stranded, quiet=longest, quiet_end=last,
                trade=trade, trade_start=start)


if __name__ == "__main__":
    for name in sys.argv[1:]:
        for path in sorted(Path(name).glob("*/*/*.metrics.json")):
            print(json.dumps(review(path)))
