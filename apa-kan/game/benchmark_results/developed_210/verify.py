"""Revalidate the published recordings using a rebuilt study binary, without repeating search."""

import argparse
from concurrent.futures import ThreadPoolExecutor
import gzip
import json
from pathlib import Path
from tempfile import TemporaryDirectory

from run import CELLS, PALETTES, SCORED, SMOKE, call, check, digest, record_line, validate


def verify(args, name):
    root = args.data
    protocol = (root / "protocol.json").read_bytes()
    check((root / f"{name}.passed").read_text() == digest(protocol), "protocol mismatch")
    config = json.loads(protocol)
    check(
        config["history_sha256"] == digest((root / "history.json").read_bytes()),
        "prior-use check changed",
    )
    manifest = (root / f"{name}.verified.jsonl").read_bytes().splitlines()
    seeds = [SMOKE] if name == "smoke" else SCORED
    pairs = [(seed, palette) for seed in seeds for palette in PALETTES]
    check(len(manifest) == 4 * len(pairs), "incomplete manifest")

    def verify_block(block):
        (seed, palette), entries = block
        with TemporaryDirectory() as tmp:
            folder = Path(tmp)
            draft = folder / "draft.json"
            draft.write_bytes(call(args.binary, "draft", seed, palette))
            opening = None
            moves = 0
            for cell, raw, expected in entries:
                path = folder / f"{cell}.json"
                path.write_bytes(raw)
                row = validate(args, seed, palette, draft, cell, path)
                if cell == "C" and name == "smoke":
                    prod = (root / f"production-{palette}.jsonl").read_bytes()
                    check(json.loads(prod) == json.loads(raw)["log"], "C smoke mismatch")
                    row["merged_record_sha256"] = digest(prod)
                check(record_line(row).rstrip() == expected, f'changed record {row["id"]}')
                check(opening in (None, row["opening"]), "unequal opening")
                opening = row["opening"]
                moves += row["moves"]
            return moves

    def blocks():
        with gzip.open(root / f"{name}.jsonl.gz", "rb") as archive:
            for i, pair in enumerate(pairs):
                entries = [
                    (cell, next(archive), manifest[i * 4 + j]) for j, cell in enumerate(CELLS)
                ]
                yield pair, entries
            check(not archive.read(1), "extra records")

    with ThreadPoolExecutor(max_workers=args.jobs) as pool:
        count = sum(pool.map(verify_block, blocks()))
    print(
        name,
        len(manifest),
        "replays and",
        len(pairs),
        "regenerated drafts,",
        count,
        "actions verified",
    )


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", type=Path, required=True)
    parser.add_argument("--jobs", type=int, default=4)
    parser.add_argument("--data", type=Path, default=Path(__file__).resolve().parent)
    parser.add_argument("--smoke-only", action="store_true")
    args = parser.parse_args()
    verify(args, "smoke")
    if not args.smoke_only:
        verify(args, "scored")
