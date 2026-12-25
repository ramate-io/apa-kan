"""Find illustrative decisions and extract any recorded turn with legal witnesses."""

import argparse
import json
import gzip
from pathlib import Path
from tempfile import TemporaryDirectory

import run


def action(a):
    return [a.get(k) for k in ("kind", "from", "to", "bench_index")]


def blocks(directory, pair):
    path = directory / f"pair-{pair:02}.jsonl.gz"
    with gzip.open(path) as f:
        for header in f:
            record = json.loads(header)["record"]
            s, log = record["spec"], record["log"]
            key = f"{pair:02}-{s['order']}-{s['size']}-{s['profile']}-{record['cell']}"
            yield key, log, [json.loads(next(f)) for _ in log["actions"]]


def first(cases, key, log, row, label):
    if label not in cases:
        cases[label] = [key, row["turn"], row["player"], log["end"].get("winner")]


def find(directory):
    cases = {}
    for path in sorted(directory.glob("pair-*.jsonl.gz")):
        pair = int(path.name[5:7])
        for key, log, rows in blocks(directory, pair):
            if "-27-natural-" not in key:
                continue
            if key.endswith("-C"):
                control, before = log["actions"], rows
                for row, move in zip(rows, control):
                    chosen = row["chosen"]
                    flags = chosen["flags"]
                    common = row["clean_common"]
                    for k, flag in (("gain", "clean_flip"), ("capture", "clean_capture")):
                        if (common[k] and flag in flags and row["phase"] == "free"
                                and common["count"] == 1):
                            first(cases, key, log, row, "same_target_" + k)
                    if row["clean_cap_gain"]["count"] and not any(row["common"][x] for x in ("capture", "gain")):
                        first(cases, key, log, row, "same_target_declined")
                    if "displaced_spoiled" in flags:
                        first(cases, key, log, row, "spoiled_swap")
                    for site, tile, losses in chosen["blocked"]:
                        if all(victim != tile for _, victim in losses):
                            first(cases, key, log, row, "lost_neighbor")
                    if chosen["braid_saved"]:
                        first(cases, key, log, row, "braid_protection")
                    if move.get("captures") and not move.get("piece", {}).get("zag_rings"):
                        first(cases, key, log, row, "without_initiator_zag")
                continue
            for move, row, a, b in zip(log["actions"], rows, control, before):
                if action(move) != action(a):
                    if (key.endswith("-Flip") and row["kind"] == "ADD" and b["bans"]
                            and row["legal"] > b["legal"]):
                        first(cases, key, log, row, "expanded_add_set_at_first_divergence")
                    if key.endswith("-Remove") and "gain" in b["chosen"]["flags"] and "capture" in row["chosen"]["flags"]:
                        first(cases, key, log, row, "capture_instead_at_first_divergence")
                    break
                if key.endswith("-Flip") and b["chosen"]["blocked"] and move.get("flips"):
                    first(cases, key, log, row, "same_line_flip_before_divergence")
                if move.get("captures") != a.get("captures") or move.get("flips") != a.get("flips"):
                    break
    print(json.dumps(cases, indent=2))


def legal_lines(directory, key, binary):
    """Reproduce ordered legal actions from the original record bytes."""
    with TemporaryDirectory() as tmp, gzip.open(directory / ("pair-" + key[:2] + ".jsonl.gz")) as f:
        for line in f:
            row = json.loads(line)
            if "record" not in row:
                continue
            r = row["record"]
            if run.key(r["spec"], r["cell"]) != key:
                continue
            draft = Path(tmp) / "draft.json"
            draft.write_text(run.encode(r["log"]["setup"]))
            record = Path(tmp) / "record.json"
            record.write_bytes(line[len(b'{"record":'):].rsplit(b',"static":', 1)[0] + b"\n")
            return run.call(binary, "legal", run.encode(r["spec"]), draft, r["cell"], record).decode().splitlines()
    raise ValueError("unknown game")


def display(directory, key, turns, binary):
    legal = legal_lines(directory, key, binary) if binary else None
    for name, log, rows in blocks(directory, int(key.split("-")[0])):
        if name != key:
            continue
        print(json.dumps(dict(id=key, length=len(rows), end=log["end"])))
        for turn in turns or range(1, len(rows) + 1):
            if not 1 <= turn <= len(rows):
                raise ValueError("turn outside recording")
            out = dict(move=log["actions"][turn-1], decision=rows[turn-1])
            if legal:
                out["legal_actions"] = legal[turn-1]
            print(json.dumps(out))
        return
    raise ValueError("unknown game")


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("directory", type=Path)
    parser.add_argument("game", nargs="?")
    parser.add_argument("turns", type=int, nargs="*")
    parser.add_argument("--legal-binary", type=Path)
    args = parser.parse_args()
    if args.game:
        display(args.directory, args.game, args.turns, args.legal_binary)
    else:
        find(args.directory)
