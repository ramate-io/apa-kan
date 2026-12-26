"""Validate the packed archive independently of the runner's work directories."""

import argparse
import gzip
import json
import subprocess
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
from tempfile import TemporaryDirectory

import run
from run import check, encode, sha


def negative(binary, spec, draft, record, folder):
    path = folder / "negative.json"
    value = json.loads(record)
    moves = value["log"]["actions"]
    for name, obj, field, bad in [
        ("pair", value["spec"], "pair", 40),
        ("cell", value, "cell", "Flip"),
        ("budget", value["log"], "budget_iters", 649),
        ("counters", moves[0], "search_nodes", 33001),
        ("move", moves[0], "to", 0),
        ("truncation", value["log"], "actions", moves[:-1]),
        ("picks", value["log"]["setup"], "p1_pick7", []),
    ]:
        good = obj[field]
        check(good != bad, name)
        obj[field] = bad
        path.write_text(encode(value) + "\n")
        obj[field] = good
        result = subprocess.run(
            [binary, "replay", encode(spec), draft, "C", path], capture_output=True
        )
        check(result.returncode == 1, f"{name} was accepted or panicked")


def verify_pair(args, pair, efforts):
    results = []
    decks = {}
    path = args.stage / f"pair-{pair:02}.jsonl.gz"
    with TemporaryDirectory() as tmp, gzip.open(path, "rb") as data:
        folder = Path(tmp)
        natural = folder / "natural"
        draft = folder / "draft.json"
        record = folder / "record.json"
        for spec, cells in run.grid(pair):
            arg = encode(spec)
            effort = efforts[run.key(spec, "draft")]
            n = spec["size"]
            check(effort["spec"] == spec, "wrong draft")
            check(effort["pools"] == [n, n, n - 7, n - 7], "picker input")
            if args.redraft:
                proc = subprocess.run([args.binary, "draft", arg], check=True, capture_output=True)
                setup = json.loads(proc.stdout)
                check(
                    effort == dict(spec=spec, **json.loads(proc.stderr), diagnostics=setup["draft"]),
                    "regenerated effort or diagnostics differ",
                )
            elif not cells:
                continue
            else:
                setup = None
            baseline = None
            for cell in cells:
                header = next(data)
                bundle = json.loads(header)
                raw = header[len(b'{"record":'):].rsplit(b',"static":', 1)[0] + b"\n"
                record.write_bytes(raw)
                game = bundle["record"]["log"]
                if setup is None:
                    setup = game["setup"]
                check(game["setup"] == setup, "unmatched setup")
                draft.write_text(encode(setup))
                if spec["profile"] == "natural" and cell == "C":
                    natural.write_bytes(draft.read_bytes())
                static = json.loads(run.call(args.binary, "static", arg, natural))
                check(static == bundle["static"], "static rescoring")
                fp, rows = run.inspect(args.binary, spec, cell, record, draft, static)
                check(rows == b"".join(next(data) for _ in game["actions"]), "decision mismatch")
                if cell == "C":
                    baseline = fp
                check(fp["initial"] == baseline["initial"], "different starts")
                if pair < 2 and n == 27 and cell == "C":
                    prefix = run.HERE / "references" / f"{pair}{spec['order']}"
                    check(game == json.loads(prefix.with_suffix(".jsonl").read_bytes()), "control")
                    check(fp["legal"] == sha(prefix.with_suffix(".legal").read_bytes()), "legality")
                    if pair == 0 and spec["order"] == "AB":
                        negative(args.binary, spec, draft, raw, folder)
                results.append(fp)
            check(effort["diagnostics"] == setup["draft"], "draft stats")
            for seat, account in enumerate(spec["order"], 1):
                deck = setup[f"p{seat}_deck"]
                k = account, n, spec["profile"]
                check(run.same_faces(decks.setdefault(k, deck), deck), "reversal")
                check(run.same_faces(decks[account, 27, spec["profile"]], deck[:27]), "first half")
        check(not data.read(), "extra records")
    return results


def rows(path):
    return [json.loads(line) for line in path.read_bytes().splitlines()]


def main():
    p = argparse.ArgumentParser()
    p.add_argument("stage", type=Path, help="archive/pilot or archive/score")
    p.add_argument("--binary", required=True, type=Path)
    p.add_argument("--jobs", type=int, default=1, choices=range(1, 5))
    p.add_argument("--redraft", action="store_true", help="also rerun search drafting")
    args = p.parse_args()
    protocol = (args.stage.parent / "protocol.json").read_bytes()
    check((args.stage.parent / (args.stage.name + ".passed")).read_text() == sha(protocol), "gate")
    config = json.loads(protocol)
    seeds = (run.HERE / "seeds.json").read_bytes()
    check(sha(seeds) == config["seeds"] and json.loads(seeds) == run.PLAN, "seeds")
    pairs = [s["pair"] for s in run.PLAN if s["stage"] == args.stage.name]
    check(len(pairs) in (2, 40), "stage")
    check(len(list(args.stage.glob("pair-*.jsonl.gz"))) == len(pairs), "pair count")
    effort = rows(args.stage / "effort.jsonl")
    expected = [s for i in pairs for s, _ in run.grid(i)]
    check([e["spec"] for e in effort] == expected, "draft manifest")
    efforts = {run.key(e["spec"], "draft"): e for e in effort}
    with ThreadPoolExecutor(max_workers=args.jobs) as pool:
        blocks = pool.map(lambda i: verify_pair(args, i, efforts), pairs)
        fps = [f for block in blocks for f in block]
    check(fps == rows(args.stage / "records.jsonl"), "fingerprints")
    check(any(sum(fp["late"]) for fp in fps), "no second-half picks")
    check(len(fps) == (20 if pairs[0] == 0 else 1200), "missing game")
    print(args.stage.name, len(pairs), "pairs", len(fps), "games",
          sum(f["moves"] for f in fps), "decisions", "verified",
          "redrafted", len(expected) if args.redraft else 0,
          "original binary", sha(args.binary.read_bytes()) == config["binary"])


if __name__ == "__main__":
    main()
