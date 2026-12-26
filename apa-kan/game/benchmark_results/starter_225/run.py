"""Run, resume, pack or verify the single matched experiment. Python 3.10+."""

import argparse
from concurrent.futures import ThreadPoolExecutor
from datetime import datetime, timezone
import gzip
from hashlib import sha256
import json
import os
from pathlib import Path
import platform
import subprocess
from tempfile import NamedTemporaryFile, TemporaryDirectory
from time import monotonic

from manifest import manifest
import stream

HERE = Path(__file__).resolve().parent
BASE = "b8451f327cce344e42e70e74cc385c16e88d23b4"
PROFILES = ("natural", "nobead", "nobraid", "neither", "nozag", "asymmetric")
CELLS = ("C", "Remove", "Flip", "Neither")
PLAN = manifest()


def check(ok, msg):
    if not ok:
        raise ValueError(msg)


def sha(b):
    return sha256(b).hexdigest()


def encode(obj):
    return json.dumps(obj, separators=(",", ":"), ensure_ascii=False)


def canonical(obj):
    return json.dumps(obj, sort_keys=True, separators=(",", ":")).encode()


def call(*args):
    r = subprocess.run(list(map(str, args)), capture_output=True)
    if r.returncode:
        raise RuntimeError(f"{args} returned {r.returncode} {r.stderr.decode()[-2000:]}")
    return r.stdout


def save(path, data):
    path.parent.mkdir(parents=True, exist_ok=True)
    if path.exists():
        check(data == path.read_bytes(), f"different existing {path}")
        return
    with NamedTemporaryFile(dir=path.parent, delete=False) as tmp:
        tmp.write(data)
        tmp.flush()
        os.fsync(tmp.fileno())
    os.replace(tmp.name, path)


def now():
    return datetime.now(timezone.utc).isoformat(timespec="seconds")


def log(path, data):
    with path.open("ab") as f:
        f.write(canonical(data) + b"\n")


def spec(pair, order, size, profile):
    p = PLAN[pair]
    return dict(
        pair=pair,
        order=order,
        size=size,
        profile=profile,
        seeds=[p[k] for k in order.lower()],
        extra=[p[k + "2"] for k in order.lower()],
        play=p["play"],
    )


def grid(pair):
    for order in ("AB", "BA"):
        for size in (27, 54):
            for profile in PROFILES:
                s = spec(pair, order, size, profile)
                cells = CELLS if size == 27 and profile == "natural" else ("C",)
                if pair < 2 and profile != "natural":
                    cells = ()
                yield s, cells


def key(s, cell):
    return f"{s['pair']:02}-{s['order']}-{s['size']}-{s['profile']}-{cell}"


def root(out, s):
    return out / f"{s['pair']:02}" / s["order"] / str(s["size"]) / s["profile"]


def fingerprint(s, cell, record, raw, static, rows, legal):
    game = record["log"]
    setup = game["setup"]
    check(record["spec"] == s and record["cell"] == cell, "ID mismatch")
    check(game["seed"] == s["play"] and game["rules"]["mirror_palette"] == False, "configuration")
    check(game["budget_nodes"] == 33000 and game["budget_iters"] == 650, "budget")
    check(
        game["p1_search"] == game["p2_search"] and "profile=exactplay" in game["p1_search"],
        "policy",
    )
    check(len(rows.splitlines()) == len(game["actions"]) == len(legal.splitlines()), "truncation")
    decks = [setup[p + "_deck"] for p in ("p1", "p2")]
    order = [[setup[p + "_pick7"], setup[p + "_extend"]] for p in ("p1", "p2")]
    check(
        all(len(d) == s["size"] for d in decks)
        and len({t["id"] for d in decks for t in d}) == 2 * s["size"],
        "collection cardinality",
    )
    late = [sum(d.index(t) >= 27 for part in order[i] for t in part) for i, d in enumerate(decks)]
    return dict(
        id=key(s, cell),
        record=sha(raw),
        decks=sha(canonical(decks)),
        picks=sha(canonical(order)),
        initial=sha(canonical(game["opening"])),
        static=sha(canonical(static)),
        legal=sha(legal),
        actions=sha(canonical(game["actions"])),
        outcome=sha(canonical(game["end"])),
        audit=sha(rows),
        moves=len(game["actions"]),
        late=late,
    )


def inspect(binary, s, cell, path, draft, static):
    raw = path.read_bytes()
    cmd = (encode(s), draft, cell, path)
    check(call(binary, "replay", *cmd) == raw, "strict replay")
    legal = call(binary, "legal", *cmd)
    rows = call(binary, "audit", *cmd)
    record = json.loads(raw)
    check(record["log"]["setup"] == json.loads(draft.read_bytes()), "wrong picks")
    return fingerprint(s, cell, record, raw, static, rows, legal), rows


def generate(binary, arg, path):
    run = subprocess.run([binary, "draft", arg], capture_output=True)
    check(run.returncode == 0, run.stderr.decode()[-800:])
    effort = json.loads(run.stderr)
    check(effort["rollout_calls"] * 650 == effort["rollout_samples"], "wrong rollout effort")
    save(path.with_suffix(".effort"), canonical(effort))
    return run.stdout


def produce(args, pair, order, size):
    stage = args.out / PLAN[pair]["stage"]
    directory = stage / f"{pair:02}" / order / str(size)
    directory.mkdir(parents=True, exist_ok=True)
    totals = []
    try:
        for profile in PROFILES:
            s = spec(pair, order, size, profile)
            folder = root(stage, s)
            arg = encode(s)
            step = "draft"
            t = monotonic()
            draft = folder / "draft.json"
            if not draft.exists():
                save(draft, generate(args.binary, arg, draft))
                log(
                    directory / "timing.jsonl",
                    dict(id=key(s, "draft"), seconds=round(monotonic() - t, 3)),
                )
            original = directory / "natural" / "draft.json"
            static = call(args.binary, "static", arg, original)
            save(folder / "static.json", static)
            check(generate(args.binary, arg, draft) == draft.read_bytes(), "draft regeneration")
            block = next(c for x, c in grid(pair) if x == s)
            for cell in block:
                path = folder / (cell + ".json")
                step = "play-" + cell
                if not path.exists():
                    start = monotonic()
                    save(path, call(args.binary, "play", arg, draft, cell))
                    log(
                        directory / "timing.jsonl",
                        dict(id=key(s, cell), seconds=round(monotonic() - start, 3)),
                    )
                step = "audit-" + cell
                fp, rows = inspect(args.binary, s, cell, path, draft, json.loads(static))
                save(path.with_suffix(".audit.gz"), gzip.compress(rows, compresslevel=4, mtime=0))
                if pair < 2 and size == 27 and cell == "C":
                    prefix = args.references / f"{pair}{order}"
                    check(
                        json.loads(path.read_bytes())["log"]
                        == json.loads(prefix.with_suffix(".jsonl").read_bytes()),
                        "production C log mismatch",
                    )
                    check(
                        fp["legal"] == sha(prefix.with_suffix(".legal").read_bytes()),
                        "production C legal mismatch",
                    )
                if cell != "C":
                    baseline = json.loads((folder / "C.verified").read_bytes())
                    check(
                        all(fp[k] == baseline[k] for k in ("decks", "picks", "initial")),
                        "treatment setup mismatch",
                    )
                save(path.with_suffix(".verified"), canonical(fp))
                print(now(), fp["id"], fp["moves"], fp["late"], "verified", flush=True)
                totals.append(fp)
        return totals
    except Exception as exc:
        info = dict(s=s, step=step, time=now(), reason=str(exc))
        log(directory / "failures.jsonl", info)
        print(info, flush=True)
        raise


def same_faces(a, b):
    return [{k: v for k, v in t.items() if k != "owner"} for t in a] == [
        {k: v for k, v in t.items() if k != "owner"} for t in b
    ]


def pack(args, pairs, fps):
    label = PLAN[pairs[0]]["stage"]
    folder = args.out / label
    published = args.out / "archive" / label
    timings = []
    effort = []
    for pair in pairs:
        lines = []
        decks = {}
        for s, cells in grid(pair):
            d = root(folder, s)
            setup = json.loads((d / "draft.json").read_bytes())
            effort.append(
                dict(
                    spec=s,
                    **json.loads((d / "draft.effort").read_bytes()),
                    diagnostics=setup["draft"],
                )
            )
            static = json.loads((d / "static.json").read_bytes())
            if s["profile"] == "natural":
                timings.extend(
                    json.loads(line)
                    for line in (d.parent / "timing.jsonl").read_bytes().splitlines()
                )
            for seat, account in enumerate(s["order"], 1):
                tiles = setup[f"p{seat}_deck"]
                identity = account, s["size"], s["profile"]
                check(same_faces(decks.setdefault(identity, tiles), tiles), "seat reversal differs")
                check(
                    same_faces(decks[account, 27, s["profile"]], tiles[:27]), "base tiles changed"
                )
            for cell in cells:
                raw = (d / (cell + ".json")).read_bytes().rstrip()
                lines.append(b'{"record":' + raw + b',"static":' + encode(static).encode() + b"}\n")
                lines.append(gzip.decompress((d / (cell + ".audit.gz")).read_bytes()))
        save(
            published / f"pair-{pair:02}.jsonl.gz",
            gzip.compress(b"".join(lines), compresslevel=6, mtime=0),
        )
    save(published / "records.jsonl", b"".join(canonical(fp) + b"\n" for fp in fps))
    save(published / "effort.jsonl", b"".join(canonical(t) + b"\n" for t in effort))
    save(published / "timing.jsonl", b"".join(canonical(t) + b"\n" for t in timings))


def run(args):
    check(json.loads((HERE / "seeds.json").read_bytes()) == PLAN, "seed manifest changed")
    check(not call("git", "status", "--porcelain", "--untracked-files=no"), "dirty source")
    check(call("git", "merge-base", BASE, "HEAD").decode().strip() == BASE, "wrong base")
    protocol = dict(
        base=BASE,
        experiment=call("git", "rev-parse", "HEAD").decode().strip(),
        binary=sha(args.binary.read_bytes()),
        seeds=sha((HERE / "seeds.json").read_bytes()),
        jobs=args.jobs,
        profiles=PROFILES,
        cells=CELLS,
        nodes=33000,
        iters=650,
        depth_probe=False,
        palette="standard",
        clock=False,
        rustc=call("rustc", "-Vv").decode(),
        platform=platform.platform(),
        cpu=next(
            (
                x.split(":")[-1].strip()
                for x in Path("/proc/cpuinfo").read_text().splitlines()
                if x.startswith("model name")
            ),
            None,
        ),
        quota=Path("/sys/fs/cgroup/cpu.max").read_text().strip(),
        memory=Path("/sys/fs/cgroup/memory.max").read_text().strip(),
    )
    config = canonical(protocol) + b"\n"
    published = args.out / "archive"
    save(published / "protocol.json", config)
    if args.stage == "score":
        check((published / "pilot.passed").read_text() == sha(config), "pilot required")
    pairs = [p["pair"] for p in PLAN if p["stage"] == args.stage]
    start = now()
    t = monotonic()
    # Keep capacity available to the simultaneous browser acceptance run.
    workers = min(2, args.jobs) if args.stage == "pilot" else args.jobs
    print(start, args.stage, len(pairs), "pairs", workers, "workers", flush=True)
    with ThreadPoolExecutor(max_workers=workers) as pool:
        tasks = [
            pool.submit(produce, args, i, o, n)
            for i in pairs
            for o in ("AB", "BA")
            for n in (27, 54)
        ]
        fps = [fp for task in tasks for fp in task.result()]
    check(
        [fp["id"] for fp in fps]
        == [key(s, c) for i in pairs for s, cells in grid(i) for c in cells],
        "incomplete",
    )
    check(any(sum(fp["late"]) for fp in fps), "no second-half picks")
    pack(args, pairs, fps)
    save(published / (args.stage + ".passed"), sha(config).encode())
    summary = dict(
        stage=args.stage,
        start=start,
        finish=now(),
        seconds=round(monotonic() - t, 3),
        pairs=len(pairs),
        games=len(fps),
        actions=sum(fp["moves"] for fp in fps),
        regenerated_drafts=len(pairs) * 24,
        verified=len(fps),
        workers=workers,
    )
    log(published / "runs.jsonl", summary)
    print(summary, flush=True)


if __name__ == "__main__":
    p = argparse.ArgumentParser()
    p.add_argument("stage", choices=["pilot", "score"])
    p.add_argument("--out", type=Path, required=True)
    p.add_argument("--binary", type=Path, required=True)
    p.add_argument("--references", type=Path, default=HERE / "references")
    p.add_argument("--jobs", type=int, default=4)
    run(p.parse_args())
