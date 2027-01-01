"""Run from research/flanks. Each four-game block keeps both seats and arms together."""
import gzip
import json
import os
import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
from time import monotonic

out = Path("out")
workers = int(os.environ.get("WORKERS", "4"))
replay_only = "--replay" in sys.argv

def run(job):
    seed, swap, flanks = job
    key = f"{seed}-{int(swap)}-{'flanks' if flanks else 'arc'}"
    dest = out / f"{key}.json.gz"
    env = os.environ.copy()
    env.pop('STUDY_FLANKS', None)
    if flanks:
        env['STUDY_FLANKS'] = '1'
    cmd = ['out/flanks', str(seed), str(swap).lower()]
    if dest.exists() or replay_only:
        data = gzip.decompress(dest.read_bytes())
    else:
        data = subprocess.check_output(cmd, env=env)
    if replay_only:
        frames = subprocess.check_output(cmd + ['inspect'], input=data, env=env)
        (out / f"{key}.frames.gz").write_bytes(gzip.compress(frames, mtime=0))
    else:
        subprocess.run(cmd + ['replay'], input=data, env=env, check=True)
    if not dest.exists():
        tmp = dest.with_suffix('.tmp')
        tmp.write_bytes(gzip.compress(data, mtime=0))
        tmp.rename(dest)
    print(key, len(json.loads(data)["turns"]), round(monotonic()-start,1), flush=True)

start = monotonic()
jobs = [(87021100+2*i,s,b) for i in range(20) for s in (False,True) for b in (False,True)]
with ThreadPoolExecutor(max_workers=workers) as pool:
    list(pool.map(run,jobs))
