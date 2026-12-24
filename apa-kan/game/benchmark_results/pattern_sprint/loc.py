"""Compare production and test lines without counting imported art or benchmark data."""
from collections import Counter
from difflib import SequenceMatcher
from pathlib import Path
import re
import subprocess
import sys

PIN = "0764b6396cb25146d3288c5d027a1a3cde34e5e4"


def git(*args):
    return subprocess.check_output(["git", *args], text=True)


def snapshot(ref):
    files = {}
    for path in git("ls-tree", "-r", "--name-only", ref, "apa-kan/core/src", "apa-kan/game/src").splitlines():
        if not path.endswith(".rs"):
            continue
        kind = "test" if Path(path).stem.endswith("_tests") else "production"
        end, start = None, False
        for line in git("show", ref + ":" + path).splitlines():
            stripped = line.strip()
            if not stripped or stripped.startswith("//"):
                continue
            if end is None and re.match(r"#\[cfg\((?:test\)|any\(test,)", stripped):
                end, start = line[:line.index("#")] + "}", True
            files.setdefault((path, "test" if end else kind), []).append(line)
            if end and (line == end or (start and stripped.endswith(";"))):
                end = None
            elif start and "{" in stripped:
                start = False
    return files


def compare(before, after):
    totals = Counter()
    for path, kind in before.keys() | after.keys():
        pair = path, kind
        a, b = before.get(pair, []), after.get(pair, [])
        common = sum(m.size for m in SequenceMatcher(None, a, b, autojunk=False).get_matching_blocks())
        for field, n in zip(("before", "after", "added", "removed"), (len(a), len(b), len(b)-common, len(a)-common)):
            totals[kind, field] += n
    for kind in ("production", "test"):
        print(kind, {k: totals[kind, k] for k in ("before", "after", "added", "removed")})


if __name__ == "__main__":
    target = snapshot(sys.argv[1] if len(sys.argv) > 1 else "HEAD")
    for ref in (PIN, "bce6b5439a642f493615f76e0d040674cd6f7711"):
        print(ref)
        compare(snapshot(ref), target)
