"""Synthetic data only, kept separate from any benchmark output."""
import gzip
import json
from pathlib import Path
from tempfile import TemporaryDirectory
from unittest import TestCase

from run import ALL, PALETTES, digest, paths, save
from summarize import read_stage, summarize


def example(seed):
    zero = dict.fromkeys("moves_available free_turns move_options unsupported owned moves_played shared_positions shared_cores legal_shared_positions legal_shared_cores captures self_captures repeated_starts max_no_removal nodes depth_zero truncated".split(), 0)
    return dict(zero, seed=seed, winner=1, reason="pattern_hold", families=["fan"],
                hits=["fan", "fan"], turns=2, occupancy=[0, 1, 2], outside=[0, 0, 1],
                claims=1, answered=1, no_reply=0, broken=0, breakable=0, locked=None,
                collections=["p1", "p2"], masks="book", depth_sum=3)


class Analysis(TestCase):
    def test_prefix_and_integrity(self):
        with TemporaryDirectory() as tmp:
            path = Path(tmp)
            save(path / "manifest.json", dict(stage="screen", seed=50300, cells=ALL, palettes=PALETTES))
            for cell in ALL:
                for palette in PALETTES:
                    log, trace, report = paths(path / cell / palette / "50300")
                    log.parent.mkdir(parents=True)
                    game = dict(seed=50300, actions=[{}, {}], end=dict(winner=1, reason="pattern_hold"),
                                p1_collection_fp="p1", p2_collection_fp="p2", pattern_masks_fp="book")
                    log.write_bytes(gzip.compress(json.dumps(game).encode()))
                    trace.write_bytes(gzip.compress(b""))
                    save(report, dict(cell=cell, palette=palette, seed=50300, metrics=example(50300),
                                      validated=True, play_seconds=1, replay_seconds=2,
                                      sha256=digest(log), trace_sha256=digest(trace)))
            # A lone game on the next seed cannot enter the comparison.
            for f in paths(path / ALL[0] / PALETTES[0] / "50301"):
                f.write_bytes(b"partial")
            with self.assertRaisesRegex(ValueError, "balanced"):
                read_stage(path, 2)
            _, rows = read_stage(path, None)
            self.assertEqual(len(rows), 12)
            trace.write_bytes(b"changed")
            with self.assertRaisesRegex(ValueError, "checksum"):
                read_stage(path, None)

    def test_count_one_win_per_game(self):
        one = dict(example(1), play_seconds=1, replay_seconds=2)
        two = dict(one, families=["wheel", "fan"], hits=["wheel", "fan"], winner=2)
        draw = dict(one, families=[], hits=[], winner=None, reason="turn_limit",
                    answered=0, no_reply=1, turns=1, occupancy=[0, 1], outside=[0, 0])
        data = summarize([one, one, two, draw])
        self.assertEqual(data["wdl"], [2, 1, 1])
        self.assertEqual(data["represented"], ["fan"])
        self.assertEqual(data["sole"], {"fan": 2})
        self.assertEqual(data["hits"]["fan"], 5)
        self.assertEqual(data["answered"], 3)
        self.assertEqual(data["no_reply"], 1)
        self.assertEqual(data["by_turn"][-1]["n"], 3)
        self.assertAlmostEqual(data["p1"], 2/3, places=5)
