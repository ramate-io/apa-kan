"""Check historical seed and deck_seed fields in tracked archives, including nested logs."""

import gzip, hashlib, io, json, re, subprocess, sys, tarfile
from collections import Counter
from pathlib import Path


def git(*args):
    return subprocess.check_output(["git", *args])


def records(name, data):
    if name.endswith(".tar.gz"):
        with tarfile.open(fileobj=io.BytesIO(data), mode="r:gz") as archive:
            for item in archive:
                if item.isfile() and item.name.endswith((".gz", ".json", ".jsonl")):
                    yield from records(name + "/" + item.name, archive.extractfile(item).read())
        return
    if name.endswith(".gz"):
        data = gzip.decompress(data)
    for key, x in re.findall(rb'"(seed|deck_seed|game_seed)"\s*:\s*"?(\d+)', data):
        yield name, key.decode(), int(x)


def main():
    refs = (
        sys.argv[1:]
        or git("for-each-ref", "--format=%(objectname)", "refs/remotes/origin")
        .decode()
        .splitlines()
    )
    refs = sorted(set(refs + ["7073baff52caf0a7ee0eca7d278d4cf672fddba9"]))
    cmd = git(
        "rev-list",
        "--objects",
        *refs,
        "--",
        "apa-kan/game/benchmark_results",
        "apa-kan/benchmark_results",
        "benchmark_results"
    ).decode()
    counts = Counter()
    matches = []
    inputs = []
    for row in cmd.splitlines():
        sha, _, path = row.partition(" ")
        if not path.endswith((".gz", ".jsonl", ".json")):
            continue
        blob = git("cat-file", "blob", sha)
        n = 0
        for name, key, seed in records(path, blob):
            counts[key] += 1
            n += 1
            if 90400 <= seed <= 90499 or seed == 90300:
                matches.append([sha, name, key, seed])
        inputs.append(dict(blob=sha, path=path, fields=n))
    print(
        json.dumps(
            dict(
                refs=refs,
                archives=len(inputs),
                fields=counts,
                matches=matches,
                inputs=sorted(inputs, key=lambda x: x["blob"]),
            ),
            indent=2,
        )
    )
    if matches:
        raise SystemExit(1)


if __name__ == "__main__":
    main()
