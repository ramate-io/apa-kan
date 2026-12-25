#!/usr/bin/env python3
"""Summarize replay-validated Developed games. Input contract in METRICS.md."""
import argparse
from collections import Counter, defaultdict
import gzip
import hashlib
import json
from math import ceil, sqrt
from pathlib import Path
from statistics import mean, median
import sys

CELLS = "CDEF"
PALETTES = ("standard", "permuted")
HOME = {1: {17, 18, 19, 20}, 2: {5, 6, 7, 8}}
FAMILIES = ("long-crescent", "twins", "crown", "double-triangle", "wheel", "fan")
ENDS = ("pattern_hold", "locked_out", "elimination", "repetition", "turn_limit")
KINDS = ("ADD", "MOVE", "SWAP", "RECOVER")
DIAGNOSTICS = ("add_options", "suicide_bans", "owned_multi", "unsupported", "support_lost")
CONTACT = ("ordinary", "failure", "c", "d", "e", "f", "no_penalties")
# Keep zero denominators and rare outcomes visible in the machine-readable tables.
EVENTS = """
quiet claims answered no_reply broken breakable unique unique_saved first_formation
p1_loss p2_loss shared_graveyard discard lost_ADD lost_MOVE opening_stalls
free_turns free_multi free_unsupported free_lost ordinary_actor ordinary_actor_hostile
lock_material lock_turn lock_opening lock_early lock_board lock_bench lock_unsupported
lock_lost lock_C_escape lock_empty lock_full lock_suicide lock_no_board lock_all_unsupported
""".split()


def require(ok, message):
    if not ok:
        raise ValueError(message)


def signature(action):
    return tuple(action.get(k) for k in ("kind", "from", "to", "bench_index"))


def decision(t, cell, board, bench, player):
    """Count origin support even during the mandatory opening."""
    placements, banned, multi, unsupported, lost = (t[k] for k in DIAGNOSTICS)
    require(0 <= banned <= placements == len(bench) * len(HOME[player] - board.keys()),
            "invalid ADD denominator")
    require(0 <= lost <= unsupported <= multi
            == sum(owner == player and rings > 1 for _, owner, rings in board.values()),
            "invalid support denominator")
    require(cell == "F" or not lost, "C/D/E support changed")
    examples = t["lost_actions"]
    kinds = {ex["kind"] for ex in examples}
    require(len(kinds) == len(examples) and kinds <= {"ADD", "MOVE"}
            and (cell != "C" or not examples), "invalid lost action examples")
    for example in examples:
        if example["kind"] == "ADD":
            require(example["to"] in HOME[player] - board.keys()
                    and 0 <= example["bench_index"] < len(bench), "invalid lost ADD")
        else:
            require(board[example["from"]][1] == player and example["to"] not in board,
                    "invalid lost MOVE")


def contact_counts(sites, cell, player, captures, board):
    """Apply paired set comparisons to one fixed contact snapshot."""
    m = Counter()
    actual = {c["node"] for c in captures}
    require(len(actual) == len(captures), "duplicate casualty")
    require(len({s["node"] for s in sites}) == len(sites), "duplicate receiver")
    require(actual == {s["node"] for s in sites if s[cell.lower()]}, "removal set differs")
    for s in sites:
        node, owner, enemies = s["node"], s["owner"], s["enemies"]
        require(owner == board[node][1] and 0 <= enemies <= 8, "invalid contact")
        require(all(type(s[k]) is bool for k in CONTACT), "invalid scoring flags")
        ordinary, failure, c, d, e, f, no_penalties = (s[k] for k in CONTACT)
        require(c <= e <= d <= f and e == (d if enemies >= 2 else c)
                and (not ordinary or not c) and (not failure or enemies > 0)
                and (failure or c == d), "inconsistent contact counterfactual")
        require(c <= no_penalties <= f and (cell == "F" or c == no_penalties),
                "inconsistent penalty suppression")
        dead = node in actual
        m["receivers"] += 1
        m["exposed"] += enemies > 0
        m["gated"] += enemies >= 2
        m["failure"] += failure
        m["enabled"] += failure and enemies >= 2
        m["e_over_c"] += e and not c
        m["exactly_two"] += e and not c and enemies == 2
        m["saved_vs_d"] += d and not e
        m["ordinary_victim"] += dead and ordinary
        m["removed_c"] += c
        m["extra_vs_c"] += dead and not c
        m["saved_vs_c"] += c and not dead
        m["extra_friendly"] += dead and not c and owner == player
        m["penalty_loss"] += dead and not no_penalties
        m["match_loss"] += no_penalties and not c
        m["coordinated"] += dead and not c and ordinary and owner != player and enemies >= 2
    m["extra_turns"] = int(m["extra_vs_c"] > 0)
    m["extra_friendly_turns"] = int(m["extra_friendly"] > 0)
    return m


def analyze(row):
    log, cell = row["log"], row["cell"]
    end, turns = log["end"], log["turns"]
    reason, winner = end["reason"], end.get("winner")
    require(reason in ENDS and winner in (None, 1, 2) and
            end["status"] == ("draw" if winner is None else "won"), "invalid outcome")
    require(0 < turns == len(log["actions"]) == len(row["telemetry"]) <= 200,
            "incorrect action count")
    m = Counter(turns=turns, games=1, p1=int(winner == 1), decisive=int(winner is not None))
    m.update(dict.fromkeys((*ENDS, *KINDS, *EVENTS), 0))
    m[reason] = 1
    bench = {p: [t["id"] for t in log["opening"][f"p{p}_bench"]] for p in HOME}
    board, fifo, adds = {}, [], Counter()
    first, sequence, claims, occupancy = {}, [], [], []
    incoming = []
    quiet, previous_hit = 0, False
    for i, (a, t) in enumerate(zip(log["actions"], row["telemetry"]), 1):
        p, kind = a["player"], a["kind"]
        require(i == a["turn"] and p == 2 - i % 2 and kind in KINDS, "action out of order")
        decision(t, cell, board, bench[p], p)
        m.update({k: t[k] for k in DIAGNOSTICS})
        for example in t["lost_actions"]:
            key = "lost_" + example["kind"]
            first.setdefault(key, i)
            m[key] += 1
        opening = adds[p] < 3
        legal_adds = t["add_options"] - t["suicide_bans"]
        if opening:
            m["opening_decisions"] += 1
            if not legal_adds:
                m["opening_stalls"] += 1
                first.setdefault("opening_stall", i)
            else:
                require(kind == "ADD", "compulsory opening skipped")
        if not opening or not legal_adds:
            m["free_turns"] += 1
            m["free_multi"] += t["owned_multi"]
            m["free_unsupported"] += t["unsupported"]
            m["free_lost"] += t["support_lost"]
        m[kind] += 1
        actor = a.get("piece")
        to = a.get("to")
        if kind == "ADD":
            require(legal_adds and to in HOME[p] - board.keys()
                    and bench[p].pop(a["bench_index"]) == actor["id"], "invalid ADD")
            board[to] = (actor["id"], p, actor["n_rings"])
            adds[p] += 1
        elif kind == "RECOVER":
            bench[p].append(fifo.pop(0))
        else:
            origin = a["from"]
            mover = board.pop(origin)
            require(mover[:2] == (actor["id"], p), "invalid mover")
            if kind == "SWAP":
                board[origin] = board.pop(to)
                require(board[origin][:2] == (a["partner"]["id"], a["partner_owner"]),
                        "invalid SWAP partner")
            require(to not in board, "occupied destination")
            board[to] = mover

        captures, flips = a.get("captures", []), a.get("flips", [])
        require(bool(t["sites"]) == (kind != "RECOVER"), "wrong contact scope")
        local = contact_counts(t["sites"], cell, p, captures, board)
        m.update(local)
        for key in ("coordinated", "extra_friendly", "saved_vs_d", "match_loss", "exactly_two"):
            if local[key]:
                first.setdefault(key, i)
        friendly = sum(c["owner"] == p for c in captures)
        hostile = len(captures) - friendly
        require((friendly, hostile) == (a.get("self_capture", 0), a.get("capture", 0)),
                "capture owner mismatch")
        m["casualties"] += len(captures)
        m["friendly"] += friendly
        m["hostile"] += hostile
        m["capture_turns"] += bool(captures)
        m["opponent_turns"] += bool(hostile)
        m["multi_turns"] += len(captures) > 1
        m["friendly_turns"] += bool(friendly)
        m["mutual"] += bool(friendly and hostile)
        m["exchange_pairs"] += bool(hostile and previous_hit)
        if i <= 12 and hostile and previous_hit:
            first.setdefault("early_exchange", i)
        previous_hit = bool(hostile)
        m["flips"] += len(flips)
        if kind == "ADD":
            m["add_friendly"] += friendly
            m["add_friendly_turns"] += bool(friendly)
        if i <= 12:
            m["early_friendly"] += friendly
            if friendly and hostile:
                first.setdefault("early_trade", i)
        if kind != "RECOVER" and not (actor["zag_rings"] or actor.get("bead_rings")):
            m["ordinary_actor"] += len(captures)
            m["ordinary_actor_hostile"] += hostile
        for c in captures:
            tile_id, owner, _ = board.pop(c["node"])
            require((tile_id, owner) == (c["tile_id"], c["owner"]), "invalid casualty")
            m[f"p{owner}_loss"] += 1
            require(c["dest"] in ("shared_graveyard", "discard"), "invalid route")
            m[c["dest"]] += 1
            if c["dest"] == "shared_graveyard":
                fifo.append(tile_id)
        for flip in flips:
            node = flip["node"]
            tile_id, owner, rings = board[node]
            require((tile_id, owner, 3 - owner) ==
                    (flip["tile_id"], flip["from_owner"], flip["to_owner"]), "invalid flip")
            board[node] = (tile_id, 3 - owner, rings)
        occupancy.append(len(board))
        m["peak"] = max(m["peak"], len(board))
        outside = sum(n not in HOME[o] for n, (_, o, _) in board.items())
        m["peak_outside"] = max(m["peak_outside"], outside)
        m["peak_fifo"] = max(m["peak_fifo"], len(fifo))

        armed = a.get("pattern_hold_masks", [])
        defenses = t["defenses"]
        require(defenses >= 0 and (incoming or not defenses), "defenses without Hold")
        if incoming:
            held = i == turns and reason == "pattern_hold"
            require(held or defenses, "broken Hold without legal defense")
            m["answered"] += 1
            m["broken"] += not held
            m["breakable"] += defenses > 0
            m["unique"] += defenses == 1
            m["unique_saved"] += defenses == 1 and not held
            if not held:
                first.setdefault("defense", i)
                if defenses == 1:
                    first.setdefault("unique_defense", i)
            if held:
                require(winner == 3 - p and all(hit in incoming for hit in end["pattern_hits"]),
                        "wrong Hold winner or surviving masks")
        if armed:
            require(a["pattern_hold_player"] == p, "wrong claimant")
            first.setdefault("formation", i)
            claims.extend(mask["family"] for mask in armed)
            m["claims"] += 1
            m["no_reply"] += i == turns
        if kind in ("MOVE", "SWAP") and not (captures or flips or incoming or armed):
            quiet += 1
            if quiet > m["quiet"]:
                m["quiet"] = quiet
                first["quiet_start"] = i - quiet + 1
        else:
            quiet = 0
        incoming = armed
        m["nodes"] += a.get("search_nodes", 0)
        m["depth"] += a.get("mm_depth", 0)
        m["depth_zero"] += not a.get("mm_depth")
        m["budget_hits"] += a.get("search_nodes", 0) >= 33000
        m["truncated"] += a.get("search_truncated", False)
        m["fallback"] += a.get("search_fallback", False)
        if i <= 6:
            sequence.append((signature(a), captures, flips, (reason, winner) if i == turns else None,
                             t["lost_actions"]))

    final = log["final_state"]
    for p in HOME:
        require(bench[p] == [tile["id"] for tile in final[f"p{p}_bench"]]
                and {(n, tid) for n, (tid, o, _) in board.items() if o == p}
                == {(tile["node"], tile["id"]) for tile in final[f"p{p}_board"]},
                "terminal board or bench mismatch")
    require(fifo == [tile["id"] for tile in final.get("p1_graveyard", [])],
            "terminal shared FIFO mismatch")
    m["final_fifo"] = len(fifo)
    m["contacts"] = turns - m["RECOVER"]
    m["incomplete_opening"] = int(min(adds[1], adds[2]) < 3)
    m["stalled_games"] = int(bool(m["opening_stalls"]))
    m["repeated_mutual"] = int(m["mutual"] >= 2)
    m["early_trade_games"] = int("early_trade" in first)
    m["early_exchange_games"] = int("early_exchange" in first)
    m["long_quiet_games"] = int(m["quiet"] >= 12)
    m["formed"] = int("formation" in first)
    m["first_formation"] = first.get("formation", 0)
    hits = [mask["family"] for mask in end.get("pattern_hits", [])]
    require(set(claims + hits) <= set(FAMILIES) and bool(hits) == (reason == "pattern_hold")
            and m["claims"] == m["answered"] + m["no_reply"]
            and m["answered"] - m["broken"] == m["pattern_hold"], "invalid Hold accounting")
    lock = row["lock"]
    require((lock is not None) == (reason == "locked_out"), "missing or spurious lock")
    if lock is not None:
        loser = 3 - winner
        decision(lock, cell, board, bench[loser], loser)
        require(not fifo and lock["add_options"] == lock["suicide_bans"], "lock has legal action")
        n = sum(o == loser for _, o, _ in board.values())
        m["lock_board"] = n
        m["lock_bench"] = len(bench[loser])
        m["lock_material"] = int(bool(n or bench[loser]))
        m["lock_no_board"] = int(n == 0)
        m["lock_all_unsupported"] = int(n > 0 and n == lock["unsupported"])
        m["lock_unsupported"] = lock["unsupported"]
        m["lock_lost"] = lock["support_lost"]
        m["lock_C_escape"] = int(bool(lock["lost_actions"]))
        m["lock_opening"] = int(adds[loser] < 3)
        m["lock_early"] = int(turns <= 12)
        m["lock_turn"] = turns
        obstacle = ("empty" if not bench[loser] else
                    "full" if not lock["add_options"] else "suicide")
        m["lock_" + obstacle] = 1
    return dict(seed=log["seed"], cell=cell, palette=row["palette"], winner=winner,
                reason=reason, counts=m, first=first, occupancy=occupancy, hits=hits,
                claims=claims, lock=lock, opening=sequence)


def digest(value):
    return hashlib.sha256(json.dumps(value, sort_keys=True, separators=(",", ":")).encode()).hexdigest()


def record_id(key):
    seed, palette, cell = key
    return f"{cell}/{palette}/{seed}"


def read_games(paths, smoke=False, partial=False):
    seeds = [90300] if smoke else range(90400, 90500)
    expected = [(s, p, c) for s in seeds for p in PALETTES for c in CELLS]
    games, drafts, p1_decks, masks = {}, {}, {}, set()
    for path in paths:
        with (gzip.open if path.suffix == ".gz" else open)(path, "rt", encoding="utf-8") as stream:
            for line_no, line in enumerate(stream, 1):
                try:
                    row = json.loads(line)
                    log, cell, palette = row["log"], row["cell"], row["palette"]
                    seed = log["seed"]
                    key = seed, palette, cell
                    require(key in expected and key not in games, f"foreign or duplicate ID {key}")
                    require(log["rules"]["mirror_palette"] is (palette == "permuted"),
                            "incorrect palette")
                    masks.add(log["pattern_masks_fp"])
                    require(len(masks) == 1 and all(masks), "mask identity changed")
                    setup = log["setup"]
                    for p in HOME:
                        require(len(setup[f"p{p}_pick7"]) == 7 and len(setup[f"p{p}_extend"]) == 4
                                and setup[f"p{p}_pick7"] + setup[f"p{p}_extend"]
                                == log["opening"][f"p{p}_bench"], "invalid ordered draft")
                    fp1, fp2 = log["p1_collection_fp"], log["p2_collection_fp"]
                    require(fp1 and fp2 and p1_decks.setdefault(seed, fp1) == fp1,
                            "inconsistent P1 collection")
                    fp = digest([fp1, fp2, setup, log["opening"]])
                    require(drafts.setdefault((seed, palette), fp) == fp,
                            "unpaired collection, draft or opening")
                    games[key] = analyze(row)
                    games[key]["draft_digest"] = fp
                    games[key]["draft_counters"] = {k: v for k, v in setup.get("draft", {}).items()
                                                     if isinstance(v, int)}
                except (KeyError, ValueError, IndexError, TypeError) as error:
                    raise ValueError(f"{path} line {line_no}: {error}") from error
    missing = [k for k in expected if k not in games]
    excluded = {k[0] for k in missing}
    complete = [s for s in seeds if s not in excluded]
    if missing and not partial:
        raise ValueError(f"{len(missing)} missing IDs, first {record_id(missing[0])}")
    require(complete, "no complete seed blocks")
    manifest = dict(stage="smoke" if smoke else "scored", planned=len(expected),
                    supplied=len(games), analyzed=len(complete) * 8, complete_seeds=complete,
                    omitted=[record_id(k) for k in expected if k in games and k[0] in excluded],
                    missing=[record_id(k) for k in missing], pattern_masks_fp=next(iter(masks)))
    return manifest, [games[k] for k in expected if k[0] in complete]


# Numerator and denominator are both summed within each group. Every other
# additive count has a per-game mean in the paired comparison.
RATES = {
    "decisive_p1": ("p1", "decisive"),
    "break_rate": ("broken", "answered"),
    "unique_rate": ("unique", "answered"),
    "mean_formation": ("first_formation", "formed"),
    "mean_lock_turn": ("lock_turn", "locked_out"),
    "gate_rate": ("gated", "exposed"),
    "activation_rate": ("enabled", "failure"),
    "support_rate_lost": ("support_lost", "owned_multi"),
    "unsupported_rate": ("unsupported", "owned_multi"),
    "free_unsupported_rate": ("free_unsupported", "free_multi"),
    "ban_rate": ("suicide_bans", "add_options"),
    "capture_rate": ("capture_turns", "turns"),
    "extra_friendly_rate": ("extra_friendly_turns", "contacts"),
    "add_loss_rate": ("add_friendly_turns", "ADD"),
    "budget_rate": ("budget_hits", "turns"),
    "mean_depth": ("depth", "turns"),
}


def ratio(x, y):
    return x / y if y else None


def wilson(p, n):
    if not n:
        return None
    z = 1.96
    center = p + z * z / (2 * n)
    width = z * sqrt((p * (1 - p) + z * z / (4 * n)) / n)
    return [max(0, min(1, (center + sign * width) / (1 + z * z / n))) for sign in (-1, 1)]


def quantiles(values):
    values = sorted(values)
    return dict(n=len(values), median=median(values) if values else None,
                p90=values[ceil(.9 * len(values)) - 1] if values else None,
                maximum=values[-1] if values else None)


def summarize(games):
    m, sole, multi, hits, announced, decisive = (Counter() for _ in range(6))
    by_turn = defaultdict(list)
    for game in games:
        m.update(game["counts"])
        decisive[game["seed"]] += int(game["winner"] is not None)
        families = sorted(set(game["hits"]))
        if len(families) == 1:
            sole[families[0]] += 1
        elif families:
            multi["+".join(families)] += 1
        hits.update(game["hits"])
        announced.update(game["claims"])
        for i, n in enumerate(game["occupancy"], 1):
            by_turn[i].append(n)
    rates = {name: ratio(m[x], m[y]) for name, (x, y) in RATES.items()}
    n_eff = ratio(m["decisive"] ** 2, sum(v * v for v in decisive.values()))
    distributions = {k: quantiles(g["counts"][k] for g in games
                                  if k not in ("first_formation", "lock_turn") or g["counts"][k])
                     for k in ("turns", "peak", "peak_outside", "first_formation", "lock_turn", "quiet")}
    return dict(counts=m, games=len(games), seeds=len(decisive),
                wdl=[m["p1"], len(games) - m["decisive"], m["decisive"] - m["p1"]],
                rates=rates, per_game={k: v / len(games) for k, v in m.items()},
                decisive_effective_n=n_eff, decisive_95=wilson(rates["decisive_p1"], n_eff),
                distributions=distributions, sole=sole, multi=multi, hits=hits, announced=announced,
                by_turn=[dict(turn=i, n=len(v), occupied=mean(v)) for i, v in by_turn.items()])


def cluster_difference(values):
    """Paired difference of ratios, with a delete-one-seed jackknife SE."""
    x, n, y, m = map(sum, zip(*values))
    k = len(values)
    if not n or not m:
        return dict(delta=None, interval=None)
    diff = x / n - y / m
    interval = None
    if k > 1 and all(n > b and m > d for _, b, _, d in values):
        deleted = [(x - a) / (n - b) - (y - c) / (m - d) for a, b, c, d in values]
        avg = mean(deleted)
        se = sqrt((k - 1) / k * sum((v - avg) ** 2 for v in deleted))
        if se:
            interval = [diff - 1.96 * se, diff + 1.96 * se]
    return dict(delta=diff, interval=interval)


def compare(left, right):
    require([(g["seed"], g["palette"]) for g in left] ==
            [(g["seed"], g["palette"]) for g in right], "unpaired games")
    blocks = defaultdict(lambda: (Counter(), Counter()))
    divergence = Counter()
    for a, b in zip(left, right):
        x, y = blocks[a["seed"]]
        x.update(a["counts"])
        y.update(b["counts"])
        opening = a["opening"]
        baseline = b["opening"]
        for i in range(max(len(opening), len(baseline))):
            if i >= min(len(opening), len(baseline)) or opening[i][:4] != baseline[i][:4]:
                divergence[i + 1] += 1
                if b["cell"] == "C":
                    a["first"]["opening_difference"] = i + 1
                    if i < min(len(opening), len(baseline)):
                        for ex in opening[i][4]:
                            if signature(ex) == baseline[i][0]:
                                a["first"]["C_played_lost_" + ex["kind"]] = i + 1
                break
    metrics = sorted({key for x, y in blocks.values() for key in x.keys() | y.keys()})
    specs = {k: (k, "games") for k in metrics}
    specs.update(RATES)
    return dict(games=len(left), seeds=len(blocks), opening_differences=sum(divergence.values()),
                first_difference=divergence,
                effects={k: cluster_difference([(x[num], x[den], y[num], y[den])
                                               for x, y in blocks.values()])
                         for k, (num, den) in specs.items()})


def report(manifest, games):
    groups, paired, candidates, draft_totals = {}, {}, defaultdict(list), Counter()
    for palette in (*PALETTES, "pooled"):
        selected = {}
        for cell in CELLS:
            selected[cell] = [g for g in games if g["cell"] == cell
                              and palette in ("pooled", g["palette"])]
            groups[f"{cell}/{palette}"] = summarize(selected[cell])
        for left, right in ("DC", "EC", "FC", "ED"):
            paired[f"{left}-{right}/{palette}"] = compare(selected[left], selected[right])
    for g in games:
        if g["cell"] == "C":
            draft_totals.update(g["draft_counters"])
        for event, number in g["first"].items():
            candidates[event].append(dict(cell=g["cell"], palette=g["palette"],
                                          seed=g["seed"], turn=number))
        if g["reason"] == "locked_out":
            candidates["lock"].append(dict(cell=g["cell"], palette=g["palette"],
                                           seed=g["seed"], turn=g["counts"]["turns"]))
    return dict(manifest=manifest, draft_totals=draft_totals, groups=groups, paired=paired,
                candidates=candidates, games=games)


def table(title, headings, rows):
    print(f"\n## {title}\n")
    print("| " + " | ".join(headings) + " |")
    print("|" + "---|" * len(headings))
    for row in rows:
        print("| " + " | ".join(str(x) if x is not None else "—" for x in row) + " |")


def fmt(x):
    return "—" if x is None else f"{x:.2f}"


def joined(seq):
    return "/".join("—" if x is None else str(x) for x in seq)


def interval(x, bounds, scale=1):
    if x is None:
        return "—"
    label = fmt(scale * x)
    if bounds:
        label += f" [{fmt(scale * bounds[0])}, {fmt(scale * bounds[1])}]"
    return label


def render(data):
    info = data["manifest"]
    stage = "Smoke only" if info["stage"] == "smoke" else "Scored"
    if info["missing"]:
        stage += " · interrupted sample"
    print(f"# {stage} · Developed C/D/E/F\n")
    print(f"{info['analyzed']} games in {len(info['complete_seeds'])} complete seed blocks. "
          f"{info['supplied']} supplied, {info['planned']} planned, "
          f"{len(info['omitted'])} present outside complete blocks. "
          "Pooled rows retain both palettes per seed. See [definitions](METRICS.md).")
    drafts = data["draft_totals"]
    if drafts:
        print(f"\nAcross {info['analyzed'] // 4} distinct matched drafts, the picker logged "
              f"{drafts['pick_failures']} pick failures, {drafts['collection_resamples']} collection "
              f"resamples, {drafts['collection_repairs']} collection repairs and "
              f"{drafts['extend_repairs']} extension repairs.")
    groups = data["groups"]
    table("Outcomes", ["Cell/palette", "Games", "P1 W/D/L", "P1 decisive % [95%]",
                       "Hold", "Lockout", "Elimination", "Repetition", "Cap"],
          ([k, s["games"], joined(s["wdl"]),
            interval(s["rates"]["decisive_p1"], s["decisive_95"], 100),
            *(s["counts"][e] for e in ENDS)] for k, s in groups.items()))

    def quant(s, name):
        q = s["distributions"][name]
        return joined([q["median"], q["p90"]])

    table("Development · median/p90", ["Cell/palette", "Actions", "Peak", "Peak outside",
          "Formed games", "First formation", "Longest quiet run", "Maximum quiet"],
          ([k, quant(s, "turns"), quant(s, "peak"), quant(s, "peak_outside"),
            s["counts"]["formed"], quant(s, "first_formation"), quant(s, "quiet"),
            s["distributions"]["quiet"]["maximum"]] for k, s in groups.items()))

    def counts(title, labels, keys):
        table(title, ["Cell/palette", *labels],
              ([k, *(joined(s["counts"][name] for name in pair.split("/")) for pair in keys)]
               for k, s in groups.items()))

    counts("Hold replies", ["Claims", "Answered", "Broken", "No reply", "Breakable",
           "Unique defense", "Unique played"],
           ["claims", "answered", "broken", "no_reply", "breakable", "unique", "unique_saved"])
    table("Family counts", ["Cell/palette", "Announced masks", "Sole wins", "Surviving masks",
          "Multiple-family wins"],
          ([k, *(joined(s[key][f] for f in FAMILIES) for key in ("announced", "sole", "hits")),
            sum(s["multi"].values())] for k, s in groups.items()))
    print("\nFamily order is Long Crescent, Twins, Crown, Double Triangle, Wheel, Fan.")
    table("Casualties per game", ["Cell/palette", "All", "P1", "P2", "Friendly", "Opposing",
          "Ordinary actor", "No incident zag/bead", "Flips", "To FIFO", "Discarded"],
          ([k, *(fmt(s["counts"][key] / s["games"]) for key in
                 ("casualties", "p1_loss", "p2_loss", "friendly", "hostile", "ordinary_actor",
                  "ordinary_victim", "flips", "shared_graveyard", "discard"))]
           for k, s in groups.items()))
    counts("Trades and deployment", ["Capture actions/all", "Enemy removed", "Multi", "Mutual",
           "Games ≥2 mutual", "Early mutual/exchange games", "ADDs losing friends/all ADDs", "Final FIFO total"],
           ["capture_turns/turns", "opponent_turns", "multi_turns", "mutual", "repeated_mutual",
            "early_trade_games/early_exchange_games", "add_friendly_turns/ADD", "final_fifo"])
    counts("Fixed contact snapshots · casualties unless labeled", ["Actual/C", "Extra/lost vs C",
           "Extra friendly", "Extra friendly actions/contact actions", "Penalty effect",
           "F match effect", "Coordinated"],
           ["casualties/removed_c", "extra_vs_c/saved_vs_c", "extra_friendly",
            "extra_friendly_turns/contacts", "penalty_loss", "match_loss", "coordinated"])
    counts("E gate on each cell’s own snapshots", ["Receivers", "Gate/exposed",
           "Enabled failures/possible", "E removals beyond C", "Of which exactly two enemies",
           "Saved vs D"], ["receivers", "gated/exposed", "enabled/failure", "e_over_c",
                           "exactly_two", "saved_vs_d"])
    counts("Legal choices at played starts", ["Suicide bans/placements", "Unsupported/multi",
           "Lost support vs C", "Lost ADD/MOVE starts", "Opening stalls/owed starts",
           "Stalled games", "Unfinished openings"],
           ["suicide_bans/add_options", "unsupported/owned_multi", "support_lost",
            "lost_ADD/lost_MOVE", "opening_stalls/opening_decisions", "stalled_games",
            "incomplete_opening"])
    table("Lockouts", ["Cell/palette", "Action med/p90", "≤12 actions", "Still owed",
          "With material/all", "Board/bench tiles", "Empty/full/suicide", "Unsupported/lost",
          "C escape"],
          ([k, quant(s, "lock_turn"), *(joined(s["counts"][name] for name in pair.split("/"))
            for pair in ("lock_early", "lock_opening", "lock_material/locked_out",
                         "lock_board/lock_bench", "lock_empty/lock_full/lock_suicide",
                         "lock_unsupported/lock_lost", "lock_C_escape"))] for k, s in groups.items()))
    table("Search", ["Cell/palette", "ADD/MOVE/SWAP/RECOVER", "Mean depth", "Depth zero",
          "Node hits/actions", "Truncations", "Fallbacks", "Nodes"],
          ([k, joined(s["counts"][a] for a in KINDS), fmt(s["rates"]["mean_depth"]),
            s["counts"]["depth_zero"], joined(s["counts"][a] for a in ("budget_hits", "turns")),
            s["counts"]["truncated"], s["counts"]["fallback"], s["counts"]["nodes"]]
           for k, s in groups.items()))
    for title, scale, effects in [
        ("Paired outcome changes in percentage points", 100,
         [("P1 decisive", "decisive_p1"), ("Hold", "pattern_hold"), ("Lockout", "locked_out"),
          ("Broken/answered", "break_rate")]),
        ("Paired mean changes per game", 1,
         [("Actions", "turns"), ("Peak", "peak"), ("Casualties", "casualties"),
          ("Friendly", "friendly"), ("Mutual actions", "mutual")])]:
        table(title, ["Difference/palette", "Opening differences/games", *(x for x, _ in effects)],
              ([k, joined([s["opening_differences"], s["games"]]),
                *(interval(s["effects"][name]["delta"], s["effects"][name]["interval"], scale)
                  for _, name in effects)]
               for k, s in data["paired"].items()))
    print("\nBrackets give approximate 95% intervals. Missing brackets indicate insufficient "
          "variation or too few contributing seed blocks. A dash means no denominator.")
    trace_index(data)


def trace_index(data):
    rows = []
    for cell in CELLS:
        games = [g for g in data["games"] if g["cell"] == cell]
        center = median(g["counts"]["turns"] for g in games)
        for event in ("coordinated", "early_trade", "early_exchange", "opening_stall",
                      "lock", "quiet_start", "unique_defense", "defense", "C_played_lost_ADD",
                      "C_played_lost_MOVE", "lost_ADD", "lost_MOVE", "match_loss"):
            matches = [g for g in games if (g["reason"] == "locked_out" if event == "lock"
                       else event in g["first"]) and (event != "quiet_start" or g["counts"]["quiet"] >= 12)]
            if not matches:
                continue
            game = min(matches, key=lambda g: abs(g["counts"]["turns"] - center))
            turn = game["counts"]["turns"] if event == "lock" else game["first"][event]
            rows.append([cell, event.replace("_", " "), len(matches), game["palette"], game["seed"],
                         turn, game["first"].get("opening_difference")])
    if rows:
        table("Trace candidates", ["Cell", "Event", "Eligible games", "Palette", "Seed",
              "Action", "First opening difference vs C"], rows)
        print("\nUse the same palette and seed for C. These pointers select examples for manual "
              "review by proximity to each cell’s median game length.")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("files", nargs="+", type=Path)
    parser.add_argument("--json", type=Path, help="full report, optionally ending in .gz")
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--partial", action="store_true", help="report complete eight-game blocks")
    mode.add_argument("--smoke", action="store_true", help="accept seed 90300 only")
    args = parser.parse_args()
    if args.json and args.json.resolve() in (p.resolve() for p in args.files):
        parser.error("JSON output would overwrite an input recording")
    try:
        data = report(*read_games(args.files, args.smoke, args.partial))
        if args.json:
            payload = (json.dumps(data, sort_keys=True, indent=2, allow_nan=False) + "\n").encode()
            args.json.write_bytes(gzip.compress(payload, mtime=0) if args.json.suffix == ".gz"
                                  else payload)
        render(data)
    except (ValueError, OSError) as error:
        sys.exit(str(error))


if __name__ == "__main__":
    main()
