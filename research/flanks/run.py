"""Replay, or resume a matched comparison. Never replace a failed game."""
import gzip
import json
import os
import subprocess
import sys
import zipfile
from concurrent.futures import ThreadPoolExecutor
from copy import deepcopy
from pathlib import Path
from time import monotonic

out = Path("out")
workers = int(os.environ.get("WORKERS", "4"))
replay_only = "--replay" in sys.argv
horn = "--horn" in sys.argv
trio = "--trio" in sys.argv
scythe = "--scythe5" in sys.argv
assert sum([scythe,trio,horn,"--five" in sys.argv]) <= 1
five_site = scythe or trio or horn or "--five" in sys.argv
if five_site:
    import five
    books = five.TRIO_BOOKS[1:] if trio else five.HORN_BOOKS if horn else five.BOOKS
    if scythe:
        books = ("scythe5",)
    assert "--abc" not in sys.argv and "--collectors" not in sys.argv
collectors = "--collectors" in sys.argv
if collectors:
    manifest = json.loads(Path("collectors.json").read_text())
    pairs = {row['seed']: row for row in [manifest['pilot'], *manifest['scored']]}
    assert len(pairs) == 21 and len(manifest["scored"]) == 20
    assert "--abc" not in sys.argv
arms = ("arc", "cudgel") if collectors else ("arc", "scythe", "rim") if "--abc" in sys.argv else ("arc", "flanks")


def play(seed, swap, arm, prior=None, check=False):
    env = os.environ.copy()
    for name in ["STUDY_FLANKS", "STUDY_HANDS", "STUDY_CHECK", "STUDY_BOOK"]:
        env.pop(name, None)
    env.pop("STUDY_CAPTURE_AUDIT", None)
    if five_site:
        env["STUDY_CAPTURE_AUDIT"] = "1"
    if collectors or (five_site and seed in five.COLLECTORS):
        env["STUDY_HANDS"] = str(out / f"{seed}.hands")
        if check:
            env["STUDY_CHECK"] = "1"
    if arm == "flanks":
        env["STUDY_FLANKS"] = "1"
    else:
        env["STUDY_BOOK"] = arm
    cmd = ["out/flanks", str(seed), str(swap).lower()]
    data = prior if prior is not None else subprocess.check_output(cmd, env=env)
    if check:
        expected = deepcopy(pairs[seed]["hands"])
        if swap:
            expected.reverse()
            for i, hand in enumerate(expected, 1):
                for tile in hand:
                    tile["owner"] = i
        assert json.loads(data) == expected
        return
    frames = subprocess.check_output(cmd + ["inspect"], input=data, env=env)
    result = json.loads(data)
    assert result.get("book", "flanks" if result["flanks"] else "arc") == arm
    if five_site and (scythe or horn or trio or arm in books):
        five.verify_shapes(arm, json.loads(frames))
        if seed in five.SEEDS:
            ref = five.archive(seed, swap, horn, trio, "seedtrio" if scythe else None)
            assert result["hands"] == json.loads(ref)["hands"]
    return data, frames


def run(job):
    seed, swap, arm = job
    key = f"{seed}-{int(swap)}-{arm}"
    dest = out / f"{key}.json.gz"
    control = five_site and arm not in books
    prior = None
    if dest.exists() or (replay_only and not control):
        prior = gzip.decompress(dest.read_bytes())
    if control:
        original = five.archive(seed, swap, horn, trio, arm if scythe else None)
        assert prior is None or prior == original
        prior = original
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
        if five_site:
            for seed, row in five.COLLECTORS.items():
                (out / f"{seed}.hands").write_text(json.dumps(row["hands"]))
            if "--pilot" in sys.argv:
                pilot_books = ("seedtrio","scythe5") if scythe else books
                pilots = [(760012,False,b) for b in pilot_books]*2
                data = list(pool.map(lambda job: play(*job), pilots))
                assert data[:2] == data[2:]
                assert json.loads(data[0][0])["hands"] == json.loads(data[1][0])["hands"]
                control_book = "seedtrio" if scythe else "quartet" if trio else "trident" if horn else "cudgel"
                ref = five.archive(87100210,True,horn,trio,control_book if scythe else None)
                assert play(87100210,True,control_book)[0] == ref
                print("Both pilots reproduced, confirmed geometry and control parity",round(monotonic()-start,1))
            else:
                list(pool.map(run, five.jobs(horn,trio,scythe)))
        elif collectors:
            for seed, row in pairs.items():
                (out / f"{seed}.hands").write_text(json.dumps(row["hands"]))
            jobs = [(row["seed"], s, b) for row in manifest["scored"] for s in (False,True) for b in arms]
            list(pool.map(lambda j: play(*j, check=True), jobs))
            print("Verified all 80 assignments", flush=True)
            if "--pilot" in sys.argv:
                seed = manifest["pilot"]["seed"]
                pilots = [(seed, False, arm) for arm in arms]*2
                data = list(pool.map(lambda job: play(*job), pilots))
                assert data[:2] == data[2:]
                assert json.loads(data[0][0])["hands"] == json.loads(data[1][0])["hands"]
                print("Collector pilot repeats passed", round(monotonic()-start,1))
            else:
                list(pool.map(run, jobs))
        elif "--pilot" in sys.argv:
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
