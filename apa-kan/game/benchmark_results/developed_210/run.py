"""One global pool, one draft per seed and palette. Atomically preserve every result."""

from concurrent.futures import ThreadPoolExecutor
from datetime import datetime, timezone
from hashlib import sha256
from pathlib import Path
from time import monotonic
import argparse, gzip, json, os, platform, subprocess, tempfile

CELLS = "CDEF"
PALETTES = ("standard", "permuted")
SMOKE = 90300
SCORED = list(range(90400, 90500))


def digest(data):
    return sha256(data).hexdigest()


def canonical(obj):
    return json.dumps(obj, sort_keys=True, separators=(",", ":")).encode()


def git(*args):
    return subprocess.check_output(["git", *args], text=True).strip()


def utc():
    return datetime.now(timezone.utc).isoformat(timespec="seconds")


def call(*cmd):
    proc = subprocess.run([str(x) for x in cmd], stdout=subprocess.PIPE, stderr=subprocess.PIPE)
    if proc.returncode:
        raise RuntimeError(
            f"{cmd} returned {proc.returncode}: {proc.stderr.decode(errors='replace')}"
        )
    return proc.stdout


def check(condition, message):
    if not condition:
        raise ValueError(message)


def store(path, data):
    path.parent.mkdir(exist_ok=True, parents=True)
    if path.exists():
        check(path.read_bytes() == data, f"refusing to replace {path}")
    else:
        with tempfile.NamedTemporaryFile(dir=path.parent, delete=False) as tmp:
            tmp.write(data)
            tmp.flush()
            os.fsync(tmp.fileno())
        os.replace(tmp.name, path)


def hardware():
    def read(path):
        return Path(path).read_text().strip() if Path(path).exists() else None

    cpu = next(
        (
            s.split(":", 1)[1].strip()
            for s in (read("/proc/cpuinfo") or "").splitlines()
            if "model name" in s
        ),
        None,
    )
    return dict(
        cpu=cpu,
        platform=platform.platform(),
        cpu_max=read("/sys/fs/cgroup/cpu.max"),
        memory_max=read("/sys/fs/cgroup/memory.max"),
        logical=os.cpu_count(),
        rustc=call("rustc", "-Vv").decode().strip(),
        cargo=call("cargo", "-V").decode().strip(),
    )


def record_line(obj):
    return canonical(obj) + b"\n"


def validate(args, seed, palette, draft, cell, path):
    raw = path.read_bytes()
    row = json.loads(raw)
    log = row["log"]
    key = [seed, palette, cell]
    check([log["seed"], row["palette"], row["cell"]] == key, f"ID mismatch {key}")
    check(log["setup"] == json.loads(draft.read_bytes()), f"draft mismatch {key}")
    check(len(log["actions"]) == len(row["telemetry"]), f"truncated telemetry {key}")
    replay = call(args.binary, "replay", seed, palette, draft, cell, path)
    check(raw == replay, f"replayed bytes differ for {key}")
    return dict(
        id=key,
        sha256=digest(raw),
        draft=digest(canonical(log["setup"])),
        opening=digest(canonical(log["opening"])),
        trace=digest(canonical([log["actions"], row["telemetry"]])),
        moves=len(log["actions"]),
        result=log["end"]["reason"],
    )


def block(args, seed, palette):
    directory = args.out / str(seed) / palette
    directory.mkdir(exist_ok=True, parents=True)
    draft = directory / "draft.json"
    stage = "draft"
    try:
        if not draft.exists():
            store(draft, call(args.binary, "draft", seed, palette))
        rows = []
        for cell in CELLS:
            path = directory / (cell + ".json")
            stage = "play-" + cell
            t = monotonic()
            if not path.exists():
                data = call(args.binary, "play", seed, palette, draft, cell)
                store(path, data)
            stage = "validate-" + cell
            row = validate(args, seed, palette, draft, cell, path)
            check(
                len(rows) == 0 or rows[0]["opening"] == row["opening"],
                f"opening differs {directory}",
            )
            if seed == SMOKE and cell == "C":
                stage = "compare-merged-production"
                prod = directory / "merged.jsonl"
                flags = ["--permute-p2"] if palette == "permuted" else []
                if not prod.exists():
                    tmp = prod.with_suffix(".partial")
                    call(args.production, "--seed", seed, *flags, "--games-log", tmp)
                    os.replace(tmp, prod)
                check(
                    json.loads(prod.read_bytes()) == json.loads(path.read_bytes())["log"],
                    f"production parity failed {palette}",
                )
                row["merged_record_sha256"] = digest(prod.read_bytes())
            meta = path.with_suffix(".verified")
            store(meta, record_line(row))
            print(
                utc(),
                seed,
                palette,
                cell,
                row["moves"],
                row["result"],
                round(monotonic() - t, 2),
                "s verified",
                flush=True,
            )
            rows.append(row)
        stage = "regenerate"
        check(
            call(args.binary, "draft", seed, palette) == draft.read_bytes(),
            f"regenerated draft mismatch {directory}",
        )
        return rows
    except Exception as error:
        data = dict(when=utc(), seed=seed, palette=palette, stage=stage, reason=str(error))
        with (directory / "failures.jsonl").open("ab") as f:
            f.write(record_line(data))
        print(data, flush=True)
        raise


def archive(args, name, rows):
    paths = [args.out / str(s) / p / (c + ".json") for s, p, c in (r["id"] for r in rows)]
    data = b"".join(path.read_bytes().rstrip() + b"\n" for path in paths)
    store(args.out / (name + ".jsonl.gz"), gzip.compress(data, compresslevel=6, mtime=0))
    store(args.out / (name + ".verified.jsonl"), b"".join(record_line(r) for r in rows))


def run():
    p = argparse.ArgumentParser()
    p.add_argument("stage", choices=["smoke", "scored"])
    p.add_argument("--binary", type=Path, required=True)
    p.add_argument("--production", type=Path, required=True)
    p.add_argument("--main-sha", required=True)
    p.add_argument("--jobs", type=int, default=4)
    p.add_argument("--out", type=Path, required=True)
    args = p.parse_args()
    check(args.jobs > 0, "jobs must be positive")
    here = Path(__file__).resolve().parent
    history = json.loads((here / "history.json").read_bytes())
    check(not history["matches"], "seed reuse")
    check(not git("status", "--porcelain", "--untracked-files=no"), "commit tracked edits first")
    check(git("merge-base", args.main_sha, "HEAD") == args.main_sha, "wrong main ancestry")
    protocol = dict(
        main=args.main_sha,
        experiment=git("rev-parse", "HEAD"),
        jobs=args.jobs,
        binary_sha256=digest(args.binary.read_bytes()),
        production_sha256=digest(args.production.read_bytes()),
        history_sha256=digest((here / "history.json").read_bytes()),
        build="cargo build --locked --release --no-default-features -p apa-kan --bin apa-kan-bench",
        setup="mixed same-deck search pick, 7+4, exactplay",
        play="exactplay minimax vs minimax",
        nodes=33000,
        iters=650,
        depth_probe=False,
        cells=list(CELLS),
        palettes=PALETTES,
        smoke=SMOKE,
        scored=SCORED,
    )
    config = record_line(protocol)
    store(args.out / "protocol.json", config)
    if args.stage == "scored":
        check(
            (args.out / "smoke.passed").read_bytes() == digest(config).encode(),
            "perform smoke and production parity first",
        )
    t = monotonic()
    start = utc()
    seeds = [SMOKE] if args.stage == "smoke" else SCORED
    pairs = [(s, p) for s in seeds for p in PALETTES]
    print(start, args.stage, len(pairs), "paired blocks", args.jobs, "workers", flush=True)
    with ThreadPoolExecutor(max_workers=args.jobs) as pool:
        tasks = [pool.submit(block, args, s, p) for s, p in pairs]
        rows = [r for task in tasks for r in task.result()]
    check(
        [r["id"] for r in rows] == [[s, p, c] for s, p in pairs for c in CELLS], "incomplete grid"
    )
    archive(args, args.stage, rows)
    totals = dict(
        start=start,
        finish=utc(),
        elapsed_seconds=round(monotonic() - t, 3),
        machine=hardware(),
        stage=args.stage,
        config_sha256=digest(config),
        paired_blocks=len(pairs),
        games=len(rows),
        actions=sum(x["moves"] for x in rows),
        validated=len(rows),
        drafts_regenerated=len(pairs),
    )
    store(args.out / (args.stage + ".passed"), digest(config).encode())
    with (args.out / "runs.jsonl").open("ab") as f:
        f.write(record_line(totals))
    print(totals, flush=True)


if __name__ == "__main__":
    run()
