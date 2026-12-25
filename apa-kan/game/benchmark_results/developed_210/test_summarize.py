"""Artificial accounting examples only. No game engine, search or recorded games."""
from contextlib import redirect_stdout
from io import StringIO
from itertools import product
import gzip
import json
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory
from unittest import TestCase

from summarize import (CELLS, PALETTES, analyze, cluster_difference, compare, contact_counts,
                       read_games, render, report, summarize)


def site(node, owner, **changes):
    base = dict(node=node, owner=owner, enemies=0, ordinary=True, failure=False,
                c=False, d=False, e=False, f=False, no_penalties=False)
    return dict(base, **changes)


def telemetry(options, *sites):
    return dict(add_options=options, suicide_bans=0, owned_multi=0, unsupported=0,
                support_lost=0, lost_actions=[], defenses=0, sites=sites)


def example(seed=90400, palette="standard", cell="C"):
    setup, opening, final, actions, trace = {}, {}, {}, [], []
    for p in (1, 2):
        tiles = [dict(id=100*p+i, n_rings=1, zag_rings=0) for i in range(11)]
        setup[f"p{p}_pick7"], setup[f"p{p}_extend"] = tiles[:7], tiles[7:]
        opening[f"p{p}_bench"] = tiles
        final[f"p{p}_bench"] = tiles[3:]
        final[f"p{p}_board"] = []
    for i, node in enumerate((17, 5, 18, 6, 19, 7)):
        p = 1 + i % 2
        piece = opening[f"p{p}_bench"][i//2]
        actions.append(dict(kind="ADD", turn=i+1, player=p, piece=piece,
                            bench_index=0, to=node, mm_depth=2, search_nodes=33000))
        trace.append(telemetry((44, 30, 18)[i//2], site(node, p)))
        final[f"p{p}_board"].append(dict(node=node, id=piece["id"]))
    mask = dict(player=1, family="fan", nodes=[17, 18, 19])
    actions[4].update(pattern_hold_player=1, pattern_hold_masks=[mask])
    end = dict(status="won", reason="pattern_hold", winner=1, pattern_hits=[mask])
    log = dict(seed=seed, rules=dict(mirror_palette=palette == "permuted"), setup=setup,
               opening=opening, turns=6, actions=actions, final_state=final, end=end,
               pattern_masks_fp="rosette", p1_collection_fp="one", p2_collection_fp=palette)
    return dict(cell=cell, palette=palette, log=log, telemetry=trace, lock=None)


def block(seed):
    return [example(seed, p, c) for p, c in product(PALETTES, CELLS)]


class Analysis(TestCase):
    def test_cli_with_all_synthetic_ids(self):
        with TemporaryDirectory() as tmp:
            files = [Path(tmp) / f"fake-{part}.jsonl" for part in range(2)]
            for index, path in enumerate(files):
                with path.open("w") as stream:
                    for seed in range(90400 + index, 90500, 2):
                        for row in block(seed):
                            stream.write(json.dumps(row) + "\n")
            output = Path(tmp) / "report.json.gz"
            cmd = [sys.executable, "-B", Path(__file__).with_name("summarize.py"), "--json", output]
            markdown = subprocess.check_output(cmd + files)
            self.assertIn(b"800 games in 100 complete seed blocks", markdown)
            raw = output.read_bytes()
            result = json.loads(gzip.decompress(raw))
            self.assertEqual(result["groups"]["F/pooled"]["games"], 200)
            self.assertEqual(result["paired"]["D-C/pooled"]["seeds"], 100)
            self.assertEqual(markdown, subprocess.check_output(cmd + files[::-1]))
            self.assertEqual(raw, output.read_bytes())

    def test_grouping_interruption_and_smoke(self):
        with TemporaryDirectory() as tmp:
            path = Path(tmp) / "fixture.jsonl.gz"

            def supply(rows):
                path.write_bytes(gzip.compress("".join(json.dumps(r)+"\n" for r in rows).encode()))

            supply(block(90400) + block(90402) + [example(90401)])
            with self.assertRaisesRegex(ValueError, "missing"):
                read_games([path])
            data = report(*read_games([path], partial=True))
            self.assertEqual(data["manifest"]["analyzed"], 16)
            self.assertEqual(data["manifest"]["omitted"], ["C/standard/90401"])
            self.assertEqual(data["groups"]["E/pooled"]["games"], 4)
            self.assertEqual(data["groups"]["E/pooled"]["decisive_effective_n"], 2)
            self.assertEqual(data["groups"]["E/pooled"]["decisive_95"],
                             data["groups"]["E/standard"]["decisive_95"])
            self.assertEqual(data["paired"]["E-D/pooled"]["effects"]["turns"]["delta"], 0)
            with redirect_stdout(StringIO()) as out:
                render(data)
            self.assertIn("interrupted", out.getvalue())
            json.dumps(data, sort_keys=True, allow_nan=False)
            supply(block(90300))
            with self.assertRaisesRegex(ValueError, "foreign"):
                read_games([path], partial=True)
            self.assertEqual(read_games([path], smoke=True)[0]["analyzed"], 8)
            supply(block(90400) + [example()])
            with self.assertRaisesRegex(ValueError, "duplicate"):
                read_games([path], partial=True)
            rows = block(90400)
            rows[-1]["log"]["setup"]["changed"] = True
            with self.assertRaisesRegex(ValueError, "unpaired"):
                supply(rows)
                read_games([path], partial=True)

    def test_ratio_variation_is_between_seeds(self):
        r = cluster_difference([(2, 2, 0, 2), (1, 2, 1, 2)])
        self.assertEqual(r["delta"], .5)
        self.assertAlmostEqual(r["interval"][1], .5 + 1.96 * .5)
        self.assertIsNone(cluster_difference([(1, 1, 1, 1)])["interval"])
        self.assertIsNone(cluster_difference([(0, 0, 1, 1)])["delta"])

    def test_distinct_holds_and_no_reply(self):
        row = example()
        actions = row["log"]["actions"]
        fan = actions[4]["pattern_hold_masks"][0]
        twin = dict(fan, family="twins")
        actions[4]["pattern_hold_masks"].append(twin)
        row["log"]["end"]["pattern_hits"].append(twin)
        held = analyze(row)
        row["telemetry"][5]["defenses"] = 1
        actions[5].update(pattern_hold_player=2, pattern_hold_masks=[dict(fan, player=2)])
        row["log"]["end"] = dict(reason="repetition", status="draw")
        draw = analyze(row)
        stats = summarize([held, draw])
        self.assertEqual(stats["multi"], {"fan+twins": 1})
        self.assertEqual(stats["wdl"], [1, 1, 0])
        self.assertEqual(stats["counts"]["claims"], 3)
        self.assertEqual(stats["counts"]["answered"], 2)
        self.assertEqual(stats["counts"]["no_reply"], 1)
        self.assertEqual(stats["counts"]["unique_saved"], 1)
        self.assertEqual(stats["rates"]["break_rate"], .5)
        self.assertEqual(stats["rates"]["mean_depth"], 2)
        self.assertIsNone(summarize([draw])["decisive_95"])

    def test_gate_and_ordered_F_decomposition(self):
        board = {n: (n, 2, 1) for n in range(3)}
        sites = [site(0, 2, enemies=1, failure=True, d=True, f=True),
                 site(1, 2, enemies=2, failure=True, d=True, e=True, f=True),
                 site(2, 2, ordinary=False, f=True, no_penalties=True)]
        m = contact_counts(sites, "F", 1, [dict(node=n) for n in board], board)
        self.assertEqual((m["enabled"], m["failure"], m["saved_vs_d"]), (1, 2, 1))
        self.assertEqual((m["coordinated"], m["exactly_two"]), (1, 1))
        self.assertEqual((m["match_loss"], m["penalty_loss"], m["extra_vs_c"]), (1, 2, 3))
        sites[2]["no_penalties"] = False
        m = contact_counts(sites, "E", 1, [dict(node=1)], board)
        self.assertEqual((m["penalty_loss"], m["match_loss"]), (1, 0))
        with self.assertRaisesRegex(ValueError, "removal set"):
            contact_counts(sites, "D", 1, [dict(node=1)], board)

    def test_mutual_flip_and_fifo(self):
        row = example(cell="D")
        log = row["log"]
        log["end"] = dict(status="draw", reason="repetition")
        row["telemetry"][-1].update(defenses=1, sites=[
            site(7, 2, enemies=1, failure=True, d=True, f=True, ordinary=False),
            site(17, 1, enemies=1, failure=True, d=True, f=True)])
        log["actions"][-1].update(capture=1, self_capture=1, captures=[
            dict(node=17, owner=1, tile_id=100, dest="discard"),
            dict(node=7, owner=2, tile_id=202, dest="shared_graveyard")],
            flips=[dict(node=18, tile_id=101, from_owner=1, to_owner=2)])
        final = log["final_state"]
        final["p1_board"].pop(0)
        final["p2_board"].pop()
        final["p2_board"].append(final["p1_board"].pop(0))
        final["p1_bench"].append(dict(id=202))
        log["turns"] += 1
        log["actions"].append(dict(player=1, turn=7, kind="RECOVER"))
        row["telemetry"].append(telemetry(16))
        m = analyze(row)["counts"]
        self.assertEqual((m["multi_turns"], m["capture_turns"], m["mutual"]), (1, 1, 1))
        self.assertEqual((m["ordinary_actor"], m["ordinary_victim"]), (2, 1))
        self.assertEqual((m["friendly"], m["hostile"], m["flips"]), (1, 1, 1))
        self.assertEqual((m["extra_friendly"], m["extra_friendly_turns"]), (1, 1))
        self.assertEqual((m["peak_fifo"], m["final_fifo"], m["discard"]), (1, 0, 1))
        self.assertEqual((m["peak"], m["peak_outside"]), (5, 1))

    def test_unavailable_action_and_terminal_lock(self):
        a = example(cell="F")
        a["telemetry"][2].update(suicide_bans=1, lost_actions=[dict(kind="ADD", bench_index=0, to=18)])
        a["telemetry"][2]["sites"][0]["node"] = 20
        a["log"]["actions"][2]["to"] = 20
        a["log"]["final_state"]["p1_board"][1]["node"] = 20
        a["log"]["end"] = dict(status="won", reason="locked_out", winner=2)
        a["telemetry"][5]["defenses"] = 1
        a["lock"] = dict(telemetry(8), suicide_bans=8)
        left, right = analyze(a), analyze(example())
        self.assertEqual(left["counts"]["lock_material"], 1)
        self.assertEqual(left["counts"]["lock_suicide"], 1)
        self.assertEqual(compare([left], [right])["opening_differences"], 1)
        self.assertEqual(left["first"]["C_played_lost_ADD"], 3)

    def test_swap_move_and_quiet_run(self):
        row = example(cell="F")
        log = row["log"]
        log["turns"] = 8
        log["end"] = dict(reason="repetition", status="draw")
        row["telemetry"][5]["defenses"] = 1
        mover = log["actions"][0]["piece"]
        partner = log["actions"][2]["piece"]
        partner["n_rings"] = 2
        row["telemetry"][4].update(owned_multi=1, unsupported=1, support_lost=1)
        swap = dict(kind="SWAP", turn=7, player=1, piece=mover, partner=partner, partner_owner=1,
                    to=18, **{"from": 17})
        move = dict(kind="MOVE", turn=8, player=2, piece=log["actions"][1]["piece"],
                    to=4, **{"from": 5})
        log["actions"].extend([swap, move])
        row["telemetry"].extend([dict(telemetry(8, site(17, 1), site(18, 1)), owned_multi=1),
                                 telemetry(8, site(4, 2))])
        log["final_state"]["p1_board"][0]["node"] = 18
        log["final_state"]["p1_board"][1]["node"] = 17
        log["final_state"]["p2_board"][0]["node"] = 4
        game = analyze(row)
        self.assertEqual(game["first"]["quiet_start"], 7)
        self.assertEqual(game["counts"]["quiet"], 2)
        self.assertEqual(game["counts"]["peak_outside"], 1)
        self.assertEqual(game["counts"]["support_lost"], 1)
