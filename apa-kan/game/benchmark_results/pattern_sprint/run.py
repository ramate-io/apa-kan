#!/usr/bin/env python3
"""Run or revalidate a common seed prefix, one atomic game per worker.

Use --games to extend the prefix. Reinvocation checks the frozen binary
identity, replays existing games and schedules any missing IDs. A game is
published only after successful replay. Failures remain under partial/.
"""
import argparse
import concurrent.futures
import datetime
import gzip
import hashlib
import json
import os
from pathlib import Path
import platform
import subprocess
import sys
import time

BOOKS = {"I": "classic", "II": "developed"}
CAPTURES = {"A": "additive", "B": "extremum", "C": "reduced-extremum"}
ALL = [f"{book}-{column}" for book in BOOKS for column in CAPTURES]
PALETTES = ("standard", "permute")
STAGES = {"smoke": (80300, 1), "screen": (50300, 40), "confirm": (60300, 60)}


def now():
    return datetime.datetime.now(datetime.timezone.utc).isoformat(timespec="seconds")


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def save(path, data):
    tmp = path.with_suffix(".new")
    tmp.write_text(json.dumps(data, sort_keys=True, indent=2) + "\n")
    tmp.replace(path)


def command(args):
    return subprocess.check_output(args, text=True).strip()


def hardware():
    cpu = Path("/proc/cpuinfo")
    quota = Path("/sys/fs/cgroup/cpu.max")
    return dict(system=platform.platform(), cpus=os.cpu_count(),
                affinity=sorted(os.sched_getaffinity(0)) if hasattr(os, "sched_getaffinity") else None,
                model=next((line.split(":")[-1].strip() for line in cpu.read_text().splitlines()
                            if line.startswith("model name")), "") if cpu.exists() else None,
                quota=quota.read_text().strip() if quota.exists() else None)


def paths(base):
    return (base.with_suffix(".jsonl.gz"), base.with_suffix(".trace.jsonl.gz"),
            base.with_suffix(".metrics.json"))


def game(batch, directory, cell, palette, seed):
    book, column = cell.split("-")
    flags = ["--book", BOOKS[book], "--capture", CAPTURES[column], "--palette", palette,
             "--seed", str(seed), "--games", "1"]
    base = directory / cell / palette / str(seed)
    scratch = directory / "partial" / cell / palette / str(seed)
    scratch.parent.mkdir(parents=True, exist_ok=True)
    base.parent.mkdir(parents=True, exist_ok=True)
    log, trace, report = paths(base)
    temp, _, _ = paths(scratch)
    raw_trace = scratch.with_suffix(".trace.jsonl")
    meta = scratch.with_suffix(".run.json")
    jobs = batch.jobs
    bench = [str(batch.bin_dir / "apa-kan-bench"), *flags, "--jobs", "1", "--games-log", str(temp)]
    begin = time.monotonic()
    if log.exists():
        entry = json.loads(report.read_text()) if report.exists() else json.loads(meta.read_text())
        if entry["sha256"] != digest(log):
            raise ValueError(f"checksum differs: {log}")
        source = log
    else:
        if batch.replay_only:
            raise ValueError(f"missing game: {log}")
        entry = dict(started=now(), jobs=jobs, bench=bench, cell=cell, palette=palette, seed=seed)
        save(meta, entry)
        subprocess.run(bench, check=True)
        entry.update(played=now(), play_seconds=round(time.monotonic()-begin, 3), sha256=digest(temp))
        save(meta, entry)
        source = temp
    validate = [str(batch.bin_dir / "apa-kan-h2h"), "validate", *flags,
                "--log", str(source), "--trace", str(raw_trace)]
    before = time.monotonic()
    metrics = json.loads(command(validate))
    if metrics["seed"] != seed:
        raise ValueError(f"seed mismatch: {source}")
    compressed = gzip.compress(raw_trace.read_bytes(), mtime=0)
    raw_trace.unlink()
    if batch.replay_only:
        if metrics != entry["metrics"] or gzip.decompress(compressed) != gzip.decompress(trace.read_bytes()):
            raise ValueError(f"replay metrics or trace differ: {log}")
    elif source == temp:
        trace.write_bytes(compressed)
        entry.update(metrics=metrics, trace_sha256=digest(trace), validated=now(), validate=validate,
                     replay_seconds=round(time.monotonic()-before, 3))
        save(meta, entry)
        temp.replace(log)
        meta.replace(report)
    else:
        if metrics != entry["metrics"] or entry["trace_sha256"] != digest(trace):
            raise ValueError(f"metrics or trace changed: {log}")
        if not report.exists():
            meta.replace(report)
    print(now(), cell, palette, seed, "validated", entry["play_seconds"], "s",
          f"replay {time.monotonic()-before:.3f}s", flush=True)
    return entry


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--bin-dir", type=Path, default=Path("target/release"))
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--stage", required=True, choices=STAGES)
    parser.add_argument("--jobs", type=int, required=True)
    parser.add_argument("--games", type=int, help="number of seeds per game and palette")
    parser.add_argument("--cells", help="comma-separated finalists, e.g. I-A,II-C")
    parser.add_argument("--engine-sha", help="frozen source revision for the supplied binaries (default HEAD)")
    parser.add_argument("--replay-only", action="store_true", help="check retained logs, metrics and traces")
    batch = parser.parse_args()
    batch.bin_dir = batch.bin_dir.resolve()
    cells = sorted(batch.cells.split(",")) if batch.cells else ALL
    if not set(cells) <= set(ALL) or len(set(cells)) != len(cells):
        parser.error(f"expected unique cells from {ALL}")
    if batch.stage == "confirm" and len(cells) != 2:
        parser.error("specify exactly two finalists with --cells")
    if batch.stage != "confirm" and cells != ALL:
        parser.error("smoke and screen require all six games")
    seed, planned = STAGES[batch.stage]
    count = planned if batch.games is None else batch.games
    if not 1 <= count <= planned or batch.jobs < 1:
        parser.error(f"expected 1..{planned} seeds and positive jobs")
    directory = (batch.out / batch.stage).resolve()
    directory.mkdir(parents=True, exist_ok=True)
    engine = command(["git", "rev-parse", "--verify", (batch.engine_sha or "HEAD") + "^{commit}"])
    hashes = {name: digest(batch.bin_dir / name) for name in ("apa-kan-bench", "apa-kan-h2h")}
    identity = dict(engine=engine, binaries=hashes, stage=batch.stage, cells=cells,
                    palettes=list(PALETTES), seed=seed, planned_per_palette=planned,
                    protocol="minimax:minimax exactplay, mixed same-deck search pick, SUM zags, nodes:33000,iters:650, no depth probe")
    manifest = directory / "manifest.json"
    if manifest.exists():
        recorded = json.loads(manifest.read_text())
        if recorded != identity and not (batch.replay_only and
                dict(recorded, binaries=hashes) == identity):
            parser.error("incompatible revision, binaries or cells, use a separate output directory")
    elif batch.replay_only or any(directory.glob("*/*/*.jsonl.gz")):
        parser.error("missing run manifest")
    else:
        save(manifest, identity)
    started = time.monotonic()
    invocation = dict(started=now(), argv=sys.argv, hardware=hardware(), jobs=batch.jobs,
                      games=count, binaries=hashes)
    history = directory / "runs.jsonl"
    if not batch.replay_only:
        with history.open("a") as record:
            print(json.dumps(invocation), file=record)
    tasks = [(s, c, p) for s in range(seed, seed+count) for c in cells for p in PALETTES]
    print(json.dumps(invocation), flush=True)
    with concurrent.futures.ThreadPoolExecutor(max_workers=batch.jobs) as pool:
        pending = [pool.submit(game, batch, directory, c, p, s) for s, c, p in tasks]
        try:
            for future in concurrent.futures.as_completed(pending):
                future.result()
        except BaseException:
            for future in pending:
                future.cancel()
            raise
    if any(digest(batch.bin_dir / name) != fp for name, fp in hashes.items()):
        raise ValueError("binary changed during the run")
    end = dict(finished=now(), validated=len(tasks), seconds=round(time.monotonic()-started, 3))
    if not batch.replay_only:
        with history.open("a") as record:
            print(json.dumps(end), file=record)
    print(json.dumps(end), flush=True)


if __name__ == "__main__":
    main()
