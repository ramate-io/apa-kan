"""Replay, or resume a matched comparison. Never replace a failed game."""
import gzip
import json
import os
import subprocess
import sys
import zipfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
from time import monotonic

out = Path("out")
workers = int(os.environ.get("WORKERS", "4"))
replay_only = "--replay" in sys.argv
arms = ("arc", "scythe", "rim") if "--abc" in sys.argv else ("arc", "flanks")


def play(seed, swap, arm, prior=None):
    env = os.environ.copy()
    env.pop("STUDY_FLANKS", None)
    env.pop("STUDY_BOOK", None)
    if arm == "flanks":
        env["STUDY_FLANKS"] = "1"
    else:
        env["STUDY_BOOK"] = arm
    cmd = ["out/flanks", str(seed), str(swap).lower()]
    data = prior if prior is not None else subprocess.check_output(cmd, env=env)
    frames = subprocess.check_output(cmd + ["inspect"], input=data, env=env)
    result = json.loads(data)
    assert result.get("book", "flanks" if result["flanks"] else "arc") == arm
    return data, frames


def run(job):
    seed, swap, arm = job
    key = f"{seed}-{int(swap)}-{arm}"
    dest = out / f"{key}.json.gz"
    prior = gzip.decompress(dest.read_bytes()) if dest.exists() or replay_only else None
    data, frames = play(*job, prior)
    if not dest.exists():
        tmp = dest.with_suffix(".tmp")
        tmp.write_bytes(gzip.compress(data, mtime=0))
        tmp.rename(dest)
    (out / f"{key}.frames.gz").write_bytes(gzip.compress(frames, mtime=0))
    print(key, len(json.loads(data)["turns"]), round(monotonic()-start,1), flush=True)


if __name__ == "__main__":
    start = monotonic()
    with ThreadPoolExecutor(max_workers=workers) as pool:
        if "--pilot" in sys.argv:
            # Repeat each new book and independently reproduce an archived A game.
            pilots = [(760000, False, arm) for arm in ("scythe", "rim")]*2
            data = list(pool.map(lambda job: play(*job), pilots))
            assert data[:2] == data[2:]
            assert json.loads(data[0][0])["hands"] == json.loads(data[1][0])["hands"]
            a = play(87021134, True, "arc")[0]
            with zipfile.ZipFile("games.zip") as z:
                assert a == gzip.decompress(z.read("87021134-1-arc.json.gz"))
            print("Pilot repeats and control parity passed", round(monotonic()-start,1))
        else:
            jobs = [(87021100+2*i,s,b) for i in range(20) for s in (False,True) for b in arms]
            list(pool.map(run,jobs))
