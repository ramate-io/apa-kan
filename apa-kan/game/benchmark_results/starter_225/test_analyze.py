"""Small synthetic rows test the statistics and bookkeeping, without search."""
import csv
import math
from collections import Counter
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest

import analyze as a


def tile(i, p=1, **updates):
    return dict(id=i, owner=p, n_rings=1, normal_rings=1, zag_rings=0, dots=1, weight=1,
                rings=[dict(c="gbopt"[i % 5])]) | updates


def start(turn, player, kind, flags, **extra):
    options = {kind: {f: 1 for f in flags}}
    empty = dict(count=0, gain=False, capture=False)
    chosen = dict(flags=flags, blocked=[], braid_saved=[], intact=[], after=[], fifo=[],
                  own=0, loss=0, sources=[])
    return dict(turn=turn, player=player, kind=kind, options=options, chosen=chosen, phase="free",
                placements=int(kind == "ADD"), bans=0, unsupported=0, owned_multi=0, defenses=0,
                legal=1, common=empty, clean_common=empty, clean_cap_gain=empty, spoiled=None,
                swap=None, geometric=[0, 0]) | extra


def replacement_fixture():
    # Artificial masks overlap at site 0. These rows exercise accounting only.
    setup, opening = dict(draft={}), {}
    for p in a.SEATS:
        tiles = [tile(i + p * 100, p) for i in range(11)]
        key = f"p{p}"
        opening[key + "_bench"] = tiles
        setup[key + "_deck"] = tiles
        setup[key + "_pick7"] = tiles[:7]
        setup[key + "_extend"] = tiles[7:]
        setup["draft"][key] = dict(cost=11)
    masks = [dict(nodes=[0]), dict(nodes=[0, 1])]
    rows, actions, board = [], [], []
    for t, (p, i, n, budget) in enumerate(((1, 100, 0, 10), (2, 200, 2, 10), (1, 101, 1, 9)), 1):
        board.append((n, i, p))
        row = start(t, p, "ADD", ["all", "contact"], phase="forced")
        row["chosen"].update(actor=i, board=board.copy())
        rows.append(row)
        actions.append(dict(turn=t, player=p, kind="ADD", piece=dict(id=i), bench_index=0,
                            to=n, budget=budget))
    rows[2]["geometric"] = [1, 0]
    actions[-1]["pattern_hold_masks"] = masks
    row = start(4, 2, "SWAP", ["all", "contact", "enemy_swap", "loss"], phase="reply",
                swap=dict(enemy=True, displaced=100, edges={}, flipped=False))
    row["chosen"].update(actor=200, board=[(0, 200, 1), (1, 101, 1), (2, 100, 1)],
                         loss=1, intact=[0], after=[0])
    rows.append(row)
    actions.append(dict(turn=4, player=2, kind="SWAP", piece=dict(id=200), partner=dict(id=100),
                        to=0, budget=10, flips=[dict(tile_id=200, node=0, from_owner=2, to_owner=1)],
                        **{"from": 2}))
    log = dict(turns=4, setup=setup, opening=opening, actions=actions,
               end=dict(winner=1, reason="pattern_hold", pattern_hits=masks))
    spec = dict(pair=0, order="AB", size=27, profile="natural")
    return dict(spec=spec, cell="C", log=log), rows, setup


class AnalysisTest(unittest.TestCase):
    def test_supply_and_eligibility(self):
        tiles = [tile(1, emblem="rosette"), tile(6, emblem="blocker"),
                 tile(11, n_rings=2, weight=2, bead_rings=1, rings=[dict(c="b"), dict(c="b", e=True)])]
        c = a.inventory(tiles, {11})
        self.assertEqual([c[k] for k in ("bead", "normal_single", "tail", "b", "cost")], [1, 2, 1, 4, 4])
        self.assertEqual((c["normal_pairs"], c["hop_pairs"], c["pass_pairs"]), (3, 2, 3))

    def test_many_actions_one_offer_and_same_target_selection(self):
        row = start(1, 1, "SWAP", ["all", "gain", "clean_flip"], legal=8, placements=2)
        row["options"].update(MOVE=dict(all=5, capture=4, clean_capture=3),
                              ADD=dict(all=2, capture=1, clean_capture=1))
        for key in ("common", "clean_common", "clean_cap_gain"):
            row[key] = dict(count=2, gain=True, capture=False)
        c = a.decision(row, row)
        self.assertEqual((c["offer_capture"], c["alt_capture"], c["ADD_offer_capture"]), (1, 5, 1))
        self.assertEqual((c["clean_same"], c["clean_same_hit_clean_flip"]), (1, 1))
        self.assertEqual((c["clean_cap_gain_same_any_gain"], c["clean_cap_gain_other"]), (1, 0))
        row["clean_common"]["gain"] = False
        c = a.decision(row, row)
        self.assertEqual((c["clean_same_clean_flip"], c["clean_same_hit_clean_flip"]), (1, 0))

    def test_ownership_and_exact_sites_follow_the_reply(self):
        args = replacement_fixture()
        game = a.analyze(*args)
        c = game.totals
        self.assertEqual((c["replacement_flip"], c["before_sites"], c["after_sites"]), (1, 2, 2))
        self.assertEqual((c["before_foreign"], c["after_foreign"], c["after_last_flip"]), (0, 1, 1))
        self.assertEqual(game.index["last_change"][200], [4, "flip", 1])
        self.assertEqual(game.index["winning"]["after"], [200, 101])
        self.assertEqual(game.phases["pre_hold"]["decisions"], 3)
        self.assertEqual(game.index["scores"]["before_geo"], (0, 0, 0, 1))
        args[1][-1]["chosen"]["board"][0] = (0, 200, 2)
        with self.assertRaises(AssertionError):
            a.analyze(*args)

    def test_fifo_changes_owner_then_redeploys(self):
        ledger = a.Ledger(dict(p1_bench=[tile(1)], p2_bench=[tile(2, 2)]))
        ledger.board[0] = ledger.bench[2].pop()
        row = start(1, 1, "ADD", ["all", "capture", "clean_capture"])
        # Multiple scoring arcs from the same source count once for this casualty.
        row["chosen"].update(actor=1, board=[(1, 1, 1)], fifo=[2], sources=[(2, 2, 2, True, False)] * 2)
        attack = dict(player=1, piece=dict(id=1), budget=0, to=1, bench_index=0, capture=1,
                      captures=[dict(tile_id=2, owner=2, node=0, dest="shared_graveyard")])
        c = Counter()
        ledger.resolve(row, attack, c)
        self.assertEqual((c["enemy_opponent_supply_only"], c["enemy_normal_actor"]), (1, 1))
        row = start(3, 1, "RECOVER", ["all"])
        row["chosen"].update(recovered=2, board=[(1, 1, 1)])
        ledger.resolve(row, dict(piece=dict(id=2), budget=1), c)
        row = start(5, 1, "ADD", ["all"])
        row["chosen"].update(actor=2, board=[(1, 1, 1), (2, 2, 1)])
        ledger.resolve(row, dict(piece=dict(id=2), budget=0, bench_index=0, to=2), c)
        self.assertEqual((c["recovered_other"], c["redeployed"]), (1, 1))
        self.assertEqual(ledger.last_change[2], [3, "recover", 1])

    def test_jackknife_clusters_and_empty_denominators(self):
        x = {i: Counter(n=int(i < 20), d=1) for i in range(40)}
        est, lo, hi, support = a.jackknife([(1, x)], "n", "d")
        self.assertEqual((est, support), (50, 40))
        self.assertAlmostEqual(hi - 50, 2.02269092 * 50 / math.sqrt(39))
        self.assertAlmostEqual(50 - lo, hi - 50)
        self.assertEqual(a.jackknife([(1, x), (-1, x)], "n", "d"), (0, 0, 0, 40))
        x[0]["rare"] = 10
        self.assertEqual(a.jackknife([(1, x)], "rare", "rare"), (100, None, None, 1))
        self.assertEqual(a.jackknife([(1, x)], "n", "never"), (None, None, None, 0))
        x[0]["d"] = 11
        self.assertEqual(a.jackknife([(1, x)], "n", "d")[0], 40)

    def test_draw_tie_and_missing_checkpoint_are_distinct(self):
        scores = [(0,), (-1,), (2,)]
        self.assertEqual(a.lead_counts(scores, 3, 1, 0, 1)["observed"], 0)
        self.assertEqual(a.lead_counts(scores, 0, None, 0, 1)["tie_draw"], 1)
        c = a.lead_counts(scores, 1, None, 0, 1)
        self.assertEqual((c["lead_draw"], c["caught"], c["loss"]), (1, 1, 0))
        self.assertEqual(a.lead_counts(scores, 2, 1, 0, 1)["live_decisive"], 0)

    def test_matching_and_opponent_exposure(self):
        study = a.Study()
        for profile in ("natural", "asymmetric"):
            for order in ("AB", "BA"):
                record, rows, setup = replacement_fixture()
                record["spec"].update(order=order, profile=profile)
                game = a.analyze(record, rows, setup)
                study.add(game)
                self.assertEqual((game.sides[2]["converted"], game.sides[1]["received"]), (1, 1))
        study.validate(True)
        self.assertEqual(study.seats["27.asymmetric", "changed"][0]["won"], 1)
        estimates = {(g, name): value for g, name, *_, value, lo, hi in study.estimates()}
        self.assertEqual(estimates["27.changed - matched", "win_pct"], 0)

    def test_primary_contrasts_and_interaction_signs(self):
        study = a.Study()
        study.conditions = a.CELLS
        for n, captures, gains, turns in ((a.CONTROL, 2, 3, 100), ("Remove", 4, 0, 100),
                                          ("Flip", 0, 8, 100), ("Neither", 0, 0, 110)):
            for pair in range(2, 42):
                for order in ("AB", "BA"):
                    c = Counter(games=1, decisions=turns, play_capture=captures, play_gain=gains)
                    study.seen.add((n, pair, order))
                    study.blocks[n][pair].update(c)
                    study.phases[n, "all"].update(c)
        estimates = {(g, name): value for g, name, *_, value, lo, hi in study.estimates()}
        self.assertEqual(estimates["Remove - C", "capture_rate"], 2)
        self.assertEqual(estimates["Flip - C", "gain_rate"], 5)
        self.assertEqual(estimates["interaction", "decisions_game"], 10)

    def test_spoiled_action_does_not_erase_a_surviving_option(self):
        study = a.Study()
        study.conditions = [a.CONTROL]
        c = study.phases[a.CONTROL, "all"]
        c.update(offer_intact_gain=1, offer_after_gain=1, alt_intact_gain=5, alt_after_gain=2,
                 play_intact_gain=1)
        rows = {r[4]: r[7] for r in study.prevention_rows() if r[1:4] == ("all", "all", "gain")}
        self.assertEqual(rows, dict(offer=0, alt=3, play=1))

    def test_report_requires_unique_complete_blocks(self):
        study = a.Study()
        game = a.analyze(*replacement_fixture())
        study.add(game)
        with self.assertRaises(ValueError):
            study.add(game)
        with self.assertRaises(ValueError):
            study.validate(False)
        study.validate(True)
        with TemporaryDirectory() as tmp:
            study.write(Path(tmp), pilot=True)
            with (Path(tmp) / "games.csv").open() as f:
                self.assertEqual(next(csv.DictReader(f))["pattern_hold"], "1")


if __name__ == "__main__":
    unittest.main()
