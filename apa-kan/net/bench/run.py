"""Run the three delivery paths on disposable SQLite ledgers, or summarize saved samples."""
import argparse
import csv
import math
import os
from pathlib import Path
import re
import subprocess
import tempfile
import time
import urllib.error
import urllib.request


def measure(server, client, path, keys):
    # The server binary binds 0.0.0.0. Run on an isolated development host.
    with tempfile.TemporaryDirectory() as tmp:
        env = os.environ.copy()
        for k in list(env):
            if k.startswith(("APA_KAN_", "APAKAN_")):
                del env[k]
        db = str(Path(tmp) / "test.db")
        env.update(PORT="3123", APA_KAN_DATABASE_URL=db, APAKAN_LEDGER_URL="sqlite:" + db,
                   APAKAN_OPERATOR_SEED_FILE=str(Path(tmp) / "operator.seed"),
                   RUST_LOG="apakan_latency=debug")
        with tempfile.TemporaryFile() as log, subprocess.Popen(
            [server], env=env, stdout=log, stderr=log
        ) as proc:
            try:
                for _ in range(200):
                    if proc.poll() is not None:
                        raise RuntimeError("Test server exited. Check port 3123.")
                    try:
                        with urllib.request.urlopen("http://127.0.0.1:3123/v1/ledger", timeout=1):
                            break
                    except urllib.error.URLError:
                        time.sleep(0.1)
                else:
                    raise TimeoutError("Local server startup failed")
                if proc.poll() is not None:
                    raise RuntimeError("Could not start test server")
                result = subprocess.run(client, env=dict(env, **keys), text=True,
                                        stdout=subprocess.PIPE, stderr=subprocess.PIPE, timeout=240)
                if result.returncode:
                    raise RuntimeError(f"{path.stem} failed, exit {result.returncode}")
            finally:
                proc.terminate()
                proc.wait(timeout=10)
            log.seek(0)
            timings = log.read().decode()
        # Only write measurements. The public keys are copied into the control
        # runs to reproduce the same join ID, with no direct capability.
        for k, value in re.findall(r"^(PK[01])=([0-9a-f]{64})$", result.stderr, re.M):
            keys[k] = value
        for line in result.stderr.splitlines():
            if re.match(r"^([a-z_]+_us|replay_ok)=", line):
                print(path.stem, line)
        rows = list(csv.DictReader(result.stdout.splitlines()))
        if not rows:
            raise ValueError("No moves")
        for key in ("admission_us", "append_us"):
            values = re.findall(key + r"=(\d+)", timings)[3:]  # exclude create/join/reveal
            if values:
                for row, value in zip(rows, values, strict=True):
                    row[key] = value
        with path.open("w", newline="") as out:
            writer = csv.DictWriter(out, list(rows[0]), lineterminator="\n")
            writer.writeheader()
            writer.writerows(rows)


def summarize(path, limit):
    with path.open() as data:
        rows = list(csv.DictReader(data))[:limit]
    print(path.stem, len(rows), "moves, nearest rank p50/p95/p99 ms")
    for key in rows[0]:
        if key.endswith("_us"):
            report(key, [int(r[key]) for r in rows if r[key]])
    if "preview" in rows[0]:
        hits = [r for r in rows if int(r["preview"])]
        print("preview first", len(hits), "corrections", sum(int(r["corrections"]) for r in rows))
        if hits:
            report("lead on wins", [int(r["opponent_commit_us"])-int(r["opponent_state_us"])
                                    for r in hits])


def report(label, samples):
    if not samples:
        return
    samples.sort()
    print(label, *(round(samples[math.ceil(p*len(samples))-1]/1000, 2) for p in (.5, .95, .99)))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("out", type=Path)
    parser.add_argument("--bin", type=Path, help="debug or release directory with server and examples")
    parser.add_argument("--old-server", type=Path,
                        help="historical measurements only, requires a matching pre-v3 --bin")
    parser.add_argument("--paced", action="store_true",
                        help="measure 24 moves with 350 ms between turns on both live paths")
    parser.add_argument("--limit", type=int, default=24)
    args = parser.parse_args()
    if args.bin:
        args.out.mkdir(parents=True, exist_ok=False)
        keys = {}
        modes = ["direct", "push"]
        if not args.paced:
            modes.append("baseline")
            if args.old_server:
                modes.append("fallback")
        for mode in modes:
            old = args.old_server is not None and mode in ("baseline", "fallback")
            client = ([args.bin / "examples/poll"] if mode == "baseline" else
                      [args.bin / "examples/race", "poll" if old else mode])
            if args.paced:
                client.append("--paced")
            measure(args.old_server if old else args.bin / "apa-kan-server",
                    client, args.out / (mode + ".csv"), keys)
            assert len(keys) == 2
    for path in sorted(args.out.glob("*.csv")):
        summarize(path, args.limit)
