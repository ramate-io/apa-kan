"""Ordered reader for the published study. One decision row per played turn."""

from pathlib import Path
import gzip
import json


def read(path):
    files = sorted(Path(path).glob("pair-*.jsonl.gz"))
    if not files:
        raise ValueError(f"no pair files at {path}")
    for filename in files:
        with gzip.open(filename, "rb") as f:
            for line in f:
                game = json.loads(line)
                record = game["record"]
                rows = [json.loads(next(f)) for _ in record["log"]["actions"]]
                yield record, rows, game["static"]
