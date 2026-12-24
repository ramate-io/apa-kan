"""Negative validator checks on a smoke recording. Never starts a scored game."""

from copy import deepcopy
from pathlib import Path
from tempfile import TemporaryDirectory
import argparse
import json
import subprocess


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--binary", type=Path, required=True)
    parser.add_argument("--out", type=Path, required=True)
    args = parser.parse_args()
    source = args.out / "90300" / "permuted"
    row = json.loads((source / "C.json").read_bytes())
    cases = {
        "cell": (["cell"], "D"),
        "palette": (["palette"], "standard"),
        "foreign seed": (["log", "seed"], 90400),
        "budget": (["log", "budget_nodes"], 32999),
        "draft order": (["log", "setup", "p1_pick7"], row["log"]["setup"]["p1_pick7"][::-1]),
        "illegal ADD": (["log", "actions", 0, "to"], 0),
        "result": (["log", "end", "winner"], 1),
        "telemetry": (["telemetry", 0, "suicide_bans"], 100),
        "truncation": (["log", "actions"], row["log"]["actions"][:-1]),
        "surviving sites": (["log", "end", "pattern_hits", 0, "nodes"], [0, 1, 2, 3]),
    }
    with TemporaryDirectory() as tmp:
        path = Path(tmp) / "mutated.json"
        command = [args.binary, "replay", "90300", "permuted", source / "draft.json", "C", path]
        path.write_bytes((source / "C.json").read_bytes())
        if subprocess.check_output(command) != path.read_bytes():
            raise ValueError("clean replay changed")
        for name, (fields, replacement) in cases.items():
            record = deepcopy(row)
            node = record
            for field in fields[:-1]:
                node = node[field]
            node[fields[-1]] = replacement
            path.write_text(json.dumps(record))
            result = subprocess.run(command, capture_output=True)
            if result.returncode != 1 or b"panicked" in result.stderr:
                raise ValueError(f"validator should reject {name} cleanly")
            print("rejected", name)


if __name__ == "__main__":
    main()
