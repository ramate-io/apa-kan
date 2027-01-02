"""Joint #225 and #226 analysis. The only resolver is the core audit, run offline."""
import argparse
import csv
import gzip
import io
import json
import math
import statistics
from collections import Counter, defaultdict
from dataclasses import dataclass
from pathlib import Path

PROFILES = ("natural", "nobead", "nobraid", "neither", "nozag", "asymmetric")
CONTROL = "27.natural"
CELLS = (CONTROL, "Remove", "Flip", "Neither")
CONDITIONS = [f"{size}.{p}" for size in (27, 54) for p in PROFILES] + list(CELLS[1:])
KINDS = ("ADD", "MOVE", "SWAP", "RECOVER")
PHASES = ("all", "forced", "free", "reply", "pre_hold", "post_hold", "pre_geo", "post_geo")
EFFECTS = ("all", "capture", "gain", "own", "loss", "mutual", "own_only", "clean_capture",
           "clean_flip", "mixed", "contact", "intact_gain", "after_gain", "spoiled_gain", "spoiled")
SIGNS = ("positive", "negative", "neutral")
SWAPS = ("enemy_swap", "displaced_intact", "displaced_after", "displaced_flip",
         "displaced_spoiled") + tuple(f"{s}_{scope}" for s in SIGNS for scope in ("swap", "intact"))
CHOICES = {"both": ("capture", "gain", "common"),
           "clean_cap_gain": ("clean_capture", "gain", "clean_cap_gain"),
           "clean": ("clean_capture", "clean_flip", "clean_common")}
SPECIALS = ("bead", "braid", "zag")
STAGES = ("deck", "seven", "eleven", "static7", "static11", "deployed")
SUPPLY = ("tiles", "rings", "cost", *SPECIALS, "normal", "normal_single", "multi", "dots",
          "normal_pairs", "hop_pairs", "pass_pairs", "tail", "g", "b", "o", "p", "t", "m")
SCORES = ("flips", "material", "preserved", "board")
CHECKPOINTS = ("before_hold", "before_geo", 10, 20, 40, 60, 100)
SEATS = (1, 2)


def inventory(tiles, tail):
    counts = Counter(tiles=len(tiles))
    other_tiles = []
    for t in tiles:
        n = t["n_rings"]
        assert len(t["rings"]) == n == sum(t.get(k + "_rings", 0) for k in (*SPECIALS, "normal"))
        for k in (*SPECIALS, "normal"):
            counts[k] += t.get(k + "_rings", 0)
        counts.update(r["c"] for r in t["rings"])
        counts["rings"] += n
        counts["cost"] += n + ({"none": 0, "rosette": -1}.get(t.get("emblem", "none"), 1))
        counts["tail"] += t["id"] in tail
        counts["dots"] += t["dots"]
        counts["multi"] += n > 1
        counts["normal_single"] += n == t["normal_rings"] == 1
        mask = frozenset(r["c"] for r in t["rings"] if not any(r.get(k) for k in ("z", "e", "b")))
        if mask:
            for other, other_mask in other_tiles:
                if mask.isdisjoint(other_mask):
                    continue
                counts["normal_pairs"] += 1
                for mover, occupant in ((t, other), (other, t)):
                    if occupant.get("emblem") != "blocker":
                        counts["hop_pairs"] += occupant["weight"] <= mover["weight"]
                        counts["pass_pairs"] += occupant["n_rings"] >= mover["n_rings"]
            other_tiles.append((t, mask))
    return counts


def supply(setup, static, p, deployed):
    key = f"p{p}"
    deck = setup[key + "_deck"]
    assert deck == static[key + "_deck"]
    tail = {t["id"] for seat in SEATS for t in setup[f"p{seat}_deck"][27:]}
    result = Counter(sides=1)
    stages = {"deck": deck, "deployed": deployed}
    for data, seven, eleven in ((setup, "seven", "eleven"), (static, "static7", "static11")):
        stages[seven] = data[key + "_pick7"]
        stages[eleven] = stages[seven] + data[key + "_extend"]
        assert len(stages[seven]) == 7 and len(stages[eleven]) == 11
    for stage, tiles in stages.items():
        x = inventory(tiles, tail)
        if stage not in ("deck", "deployed"):
            assert x["cost"] <= 17 and max(x[c] for c in "gboptm") <= 5
            assert max(x[k] for k in SPECIALS) <= 6
        for field, count in x.items():
            result[f"{stage}_{field}"] = count
    assert result["eleven_cost"] == setup["draft"][key]["cost"]
    assert result["static11_cost"] == static["draft"][key]["cost"]
    for actual, fixed in (("seven", "static7"), ("eleven", "static11")):
        ordered = [t["id"] for t in stages[actual]]
        old = [t["id"] for t in stages[fixed]]
        result[actual + "_replaced"] = len(set(ordered) - set(old))
        result[actual + "_reordered"] = int(ordered != old)
    for field in SUPPLY:
        result[f"redraft_{field}"] = result[f"eleven_{field}"] - result[f"static11_{field}"]
    return result


def decision(row, action):
    """Count offers once per start, both overall and for each possible action kind."""
    chosen = row["chosen"]
    flags = set(chosen["flags"])
    kind = row["kind"]
    options = row["options"]
    assert kind in KINDS and all(options[kind].get(f) for f in flags)
    assert all(row[k] == action[k] for k in ("turn", "kind", "player"))
    counts = Counter(decisions=1, placements=row["placements"], bans=row["bans"],
                     any_ban=int(row["bans"] > 0), unsupported=row["unsupported"],
                     multi_starts=row["owned_multi"], defenses=row["defenses"],
                     nodes=action.get("search_nodes", 0), budget_hit=int(action.get("search_truncated", False)),
                     depth=action.get("mm_depth", 0))
    all_options = Counter()
    for k, opts in options.items():
        all_options.update(opts)
        for f, n in opts.items():
            counts[f"{k}_alt_{f}"] = n
            counts[f"{k}_offer_{f}"] = 1
    assert all_options["all"] == row["legal"]
    assert options.get("ADD", {}).get("all", 0) + row["bans"] == row["placements"]
    for f, n in all_options.items():
        counts["alt_" + f] = n
        counts["offer_" + f] = 1
    for f in flags:
        counts["play_" + f] = 1
        counts[f"{kind}_play_{f}"] = 1
    if row["phase"] == "reply":
        counts["replies"] = 1
        counts["answerable"] = int(row["defenses"] > 0)
        counts["unique_defense"] = int(row["defenses"] == 1)
    if "capture" in all_options and "clean_capture" not in all_options:
        counts["only_costly"] = 1
        counts["took_costly"] = int("capture" in flags)
        counts["mutual_required"] = int(all_options["capture"] == all_options["mutual"])
        counts["took_required"] = int(counts["mutual_required"] and "capture" in flags)
    if "clean_capture" in all_options and "gain" not in all_options:
        counts["cap_no_gain"] = 1
        counts["took_cap_no_gain"] = int("clean_capture" in flags)
    if "intact_gain" in all_options and "after_gain" not in all_options:
        counts["lost_all_gains"] = 1

    # A common ID can be hit even by a nonclean action. Keep target and purity separate.
    selected = ("clean_capture" if "clean_capture" in flags else "clean_flip" if "clean_flip" in flags
                else "other" if flags.intersection(("capture", "gain", "loss", "own")) else "neither")
    for key, (cap, gain, witness) in CHOICES.items():
        common = row[witness]
        both = cap in all_options and gain in all_options
        assert not common["count"] or both
        if both:
            for group in ([key, key + "_same"] if common["count"] else [key]):
                counts[group] = 1
                counts[f"{group}_{selected}"] = 1
                counts[f"{group}_{kind}_{selected}"] = 1
                for effect in ("capture", "gain"):
                    if effect in flags:
                        counts[f"{group}_any_{effect}"] = 1
                        if common[effect]:
                            counts[f"{group}_hit_{effect}"] = 1
                            clean = "clean_capture" if effect == "capture" else "clean_flip"
                            if clean in flags:
                                counts[f"{group}_hit_{clean}"] = 1
    return counts


def pressure(counts, action, chosen, tiles):
    actor = tiles[chosen["actor"]]
    plain = not (actor["zag_rings"] or actor.get("bead_rings"))
    for casualty in action["captures"]:
        victim = casualty["tile_id"]
        part = "enemy" if casualty["owner"] != action["player"] else "friendly"
        sources = [s for s in chosen["sources"] if s[0] == victim]
        assert sources
        roles = {"actor_supply" if s[2] == action["player"] else "opponent_supply" for s in sources}
        roles.add("both_supply" if len(roles) == 2 else next(iter(roles)) + "_only")
        if any(s[1] == victim for s in sources):
            roles.add("victim_source")
        if any(s[1] != victim for s in sources):
            roles.add("neighbor_source")
        if "victim_source" not in roles:
            roles.add("neighbors_only")
        elif "neighbor_source" not in roles:
            roles.add("victim_only")
        else:
            roles.add("both_endpoints")
        if any(s[1] == actor["id"] for s in sources):
            roles.add("initiator_source")
        if plain:
            roles.add("plain_actor")
        if actor["normal_rings"] == actor["n_rings"]:
            roles.add("normal_actor")
        if casualty.get("bead_needed"):
            roles.add("bead_needed")
        for _, source, owner, z, b in sources:
            for on, channel in ((z, "zag"), (b, "bead")):
                if on:
                    roles.add(channel)
                    roles.add(("actor_" if owner == action["player"] else "opponent_") + channel)
                    roles.add(("victim_" if source == victim else "neighbor_") + channel)
        counts[part] += 1
        for role in roles:
            counts[f"{part}_{role}"] += 1


def site_union(masks):
    return {n for mask in masks for n in mask["nodes"]}


class Ledger:
    """Reconcile stable IDs against both the action log and audited post-action boards."""
    def __init__(self, opening):
        self.bench = {p: [t["id"] for t in opening[f"p{p}_bench"]] for p in SEATS}
        self.tiles = {t["id"]: t for p in SEATS for t in opening[f"p{p}_bench"]}
        self.owners = {i: t["owner"] for i, t in self.tiles.items()}
        self.history = {i: [[0, "draft", p]] for i, p in self.owners.items()}
        self.last_change = {i: events[0] for i, events in self.history.items()}
        self.deployed = {p: set() for p in SEATS}
        self.fifo = []
        self.board = {}
        self.received = Counter()
        self.casualties = Counter()

    def positions(self):
        board = Counter(self.owners[i] for i in self.board.values())
        return {p: (self.received[p], board[p] + len(self.bench[p]), self.casualties[p], board[p])
                for p in SEATS}

    def resolve(self, row, action, counts):
        turn, p, kind, actor = (row["turn"], row["player"], row["kind"], action["piece"]["id"])
        chosen = row["chosen"]
        if kind == "RECOVER":
            assert actor == chosen["recovered"] == self.fifo[0]
            self.fifo.pop(0)
            self.bench[p].append(actor)
            if self.owners[actor] != p:
                self.last_change[actor] = [turn, "recover", p]
                counts["recovered_other"] = 1
            self.owners[actor] = p
            self.history[actor].append([turn, "recover", p])
        else:
            assert actor == chosen["actor"] and self.owners[actor] == p
            dest = action["to"]
            if kind == "ADD":
                placed = self.bench[p].pop(action["bench_index"])
                assert placed == actor
                if self.history[actor][-1][1] == "recover":
                    counts["redeployed"] = 1
                self.deployed[p].add(actor)
                self.history[actor].append([turn, "add", p])
            else:
                origin = action["from"]
                placed = self.board.pop(origin)
                assert placed == actor
                if kind == "SWAP":
                    swap = row["swap"]
                    other = self.board.pop(dest)
                    assert other == swap["displaced"] == action["partner"]["id"]
                    self.board[origin] = other
                    if swap["enemy"]:
                        for sign, n in swap["edges"].items():
                            counts["edge_" + sign] += n
                            if swap["intact"]:
                                counts["intact_edge_" + sign] += n
                            if swap["flipped"]:
                                counts["flipped_edge_" + sign] += n
                        if swap["flipped"] and "positive" not in swap["edges"]:
                            counts["flip_no_positive"] = 1
            assert dest not in self.board
            self.board[dest] = actor
        captures, flips = action.get("captures", []), action.get("flips", [])
        own = sum(c["owner"] == p for c in captures)
        losses = sum(f["from_owner"] == p for f in flips)
        assert own == chosen["own"] == action.get("self_capture", 0)
        assert losses == chosen["loss"] and len(captures) - own == action.get("capture", 0)
        gain, capture = len(flips) > losses, len(captures) > own
        effects = dict(gain=gain, capture=capture, own=bool(own), loss=bool(losses), mixed=gain and capture,
                       mutual=capture and bool(own), own_only=bool(own) and not capture,
                       clean_capture=capture and not own and not flips,
                       clean_flip=gain and not losses and not captures)
        assert all((name in chosen["flags"]) == on for name, on in effects.items())
        counts.update(gained=len(flips)-losses, lost=losses, occupied=len(chosen["board"]),
                      braid_saved=len(chosen["braid_saved"]), intact_sites=len(chosen["intact"]),
                      surviving_sites=len(chosen["after"]), spoiled_sites=len(chosen["blocked"]))
        for _, target, removed in chosen["blocked"]:
            cause = "target_removed" if any(i == target for _, i in removed) else "neighbor_removed"
            counts[cause] += 1
            if self.owners[target] != p:
                counts["gain_" + cause] += 1
                if row["swap"] and target == row["swap"]["displaced"]:
                    counts["displaced_" + cause] += 1
        if captures:
            pressure(counts, action, chosen, self.tiles)
        for c in captures:
            tile, owner, route = c["tile_id"], c["owner"], c["dest"]
            removed = self.board.pop(c["node"])
            assert removed == tile and self.owners[tile] == owner
            self.casualties[owner] += 1
            counts[route] += 1
            if route == "shared_graveyard":
                self.fifo.append(tile)
            self.history[tile].append([turn, route, owner])
        for f in flips:
            tile, owner = f["tile_id"], f["to_owner"]
            assert self.board[f["node"]] == tile and self.owners[tile] == f["from_owner"] == 3 - owner
            self.owners[tile] = owner
            self.received[owner] += 1
            self.last_change[tile] = [turn, "flip", owner]
            self.history[tile].append([turn, "flip", owner])
        assert self.fifo == chosen["fifo"] and len(self.bench[p]) == action["budget"]
        assert sorted((n, i, self.owners[i]) for n, i in self.board.items()) == sorted(
            tuple(x) for x in chosen["board"])

    def composition(self, sites, p, stage, total):
        ids = [self.board[n] for n in sorted(sites)]
        assert all(self.owners[i] == p for i in ids)
        c = Counter(formations=1, sites=len(ids))
        for i in ids:
            events = [e for _, e, _ in self.history[i]]
            c["foreign"] += self.tiles[i]["owner"] != p
            c["flipped"] += "flip" in events
            c["recovered"] += "recover" in events
            c["redeployed"] += events.count("add") >= 2
            c["last_" + self.last_change[i][1]] += 1
        for field in ("foreign", "flipped", "recovered", "redeployed", "last_flip", "last_recover"):
            c["with_" + field] = int(c[field] > 0)
        total.update({f"{stage}_{field}": value for field, value in c.items()})
        return ids


def survived(masks, ledger, player):
    return [m for m in masks if all(ledger.owners.get(ledger.board.get(n)) == player for n in m["nodes"])]


def lead_counts(scores, checkpoint, winner, index, threshold):
    counts = Counter(games=1)
    if checkpoint is None or checkpoint >= len(scores):
        return counts
    value = scores[checkpoint][index]
    counts["observed"] = 1
    counts["terminal"] = int(checkpoint == len(scores) - 1)
    counts["unresolved"] = int(not winner)
    if not value:
        counts["tie"] = 1
        counts["tie_draw"] = int(not winner)
    elif abs(value) >= threshold:
        leader = 1 if value > 0 else 2
        counts["lead"] = 1
        counts["p1_lead"] = int(leader == 1)
        counts["lead_draw"] = int(not winner)
        counts["win"] = int(leader == winner)
        counts["loss"] = int(bool(winner) and leader != winner)
        counts["decisive"] = int(bool(winner))
        counts["live_decisive"] = int(not counts["terminal"] and bool(winner))
        counts["live_win"] = int(not counts["terminal"] and leader == winner)
        counts["caught"] = int(any(s[index] * value <= 0 for s in scores[checkpoint + 1:]))
        counts["grew"] = int(scores[-1][index] * value > value * value)
    else:
        counts["below"] = 1
    return counts


@dataclass
class Game:
    pair: int
    order: str
    condition: str
    totals: Counter
    sides: dict
    phases: dict
    leads: dict
    index: dict


def analyze(record, rows, static):
    spec, log, cell = record["spec"], record["log"], record["cell"]
    pair, order = spec["pair"], spec["order"]
    condition = f"{spec['size']}.{spec['profile']}" if cell == "C" else cell
    assert condition in CONDITIONS and (cell == "C" or (spec["size"], spec["profile"]) == (27, "natural"))
    actions, end = log["actions"], log["end"]
    assert len(rows) == len(actions) == log["turns"] > 0
    winner, reason = end.get("winner"), end["reason"]
    ledger = Ledger(log["opening"])
    first = next((a["turn"] for a in actions if a.get("pattern_hold_masks")), None)
    # The geometric observation at the START of t is the board AFTER t-1.
    geo = next((r["turn"] - 1 for r in rows if any(r["geometric"])), None)
    totals = Counter(games=1, p1=int(winner == 1), p2=int(winner == 2), draw=int(not winner),
                     first=first or 0, formed=int(bool(first)), first_geo=geo or 0,
                     geometric=int(geo is not None), **{reason: 1})
    if first:
        first_player = actions[first-1]["player"]
        totals["formed_p1"] = int(first_player == 1)
        totals["first_won"] = int(first_player == winner)
    phases = defaultdict(Counter)
    sides = {p: Counter() for p in SEATS}
    events = defaultdict(list)
    states = [ledger.positions()]
    quiet = crowded = 0
    winning = {}
    for t, (a, row) in enumerate(zip(actions, rows), 1):
        assert row["turn"] == t
        p, kind = a["player"], a["kind"]
        counts = decision(row, a)
        masks = actions[t-2].get("pattern_hold_masks", []) if t > 1 else []
        assert bool(masks) == (row["phase"] == "reply")
        final_hold = t == len(rows) and reason == "pattern_hold"
        if final_hold:
            assert masks and 3 - p == winner
            sites = site_union(end["pattern_hits"])
            winning["sites"] = sorted(sites)
            winning["before"] = ledger.composition(sites, winner, "before", totals)
        ledger.resolve(row, a, counts)
        states.append(ledger.positions())
        if masks:
            kept = survived(masks, ledger, 3 - p)
            assert bool(kept) == final_hold
            counts["broken"] = int(not kept)
            assert not counts["broken"] or counts["answerable"]
        if final_hold:
            assert kept == end["pattern_hits"]
            winning["after"] = ledger.composition(sites, winner, "after", totals)
            for i, j in zip(winning["before"], winning["after"]):
                if i != j:
                    counts["replaced_site"] += 1
                    if kind == "SWAP" and any(f["tile_id"] == j for f in a.get("flips", [])):
                        counts["replacement_flip"] = 1
        if a.get("pattern_hold_masks"):
            ledger.composition(site_union(a["pattern_hold_masks"]), p, "announced", totals)
            counts["announced"] = 1
        if counts["play_displaced_spoiled"]:
            events["spoiled_swap"].append(t)
        if row["spoiled"]:
            events["spoiled_option"].append(t)
        for key in ("announced", "broken", "replacement_flip", "braid_saved", "flip_no_positive",
                    "play_capture", "play_gain", "play_mutual", "play_own_only", "play_spoiled",
                    "play_displaced_flip", "play_loss", "play_spoiled_gain", "redeployed",
                    "RECOVER_play_all", "mutual_required", "lost_all_gains",
                    "clean", "clean_same", "clean_cap_gain", "clean_cap_gain_same", "both_same",
                    "clean_clean_flip", "clean_clean_capture", "clean_neither",
                    "clean_same_hit_clean_flip", "clean_same_hit_clean_capture",
                    "clean_cap_gain_any_gain", "both_same_hit_capture", "both_same_hit_gain"):
            if counts[key]:
                events[key].append(t)
        if counts["enemy_normal_actor"]:
            events["normal_capture"].append(t)
        for bucket in (row["phase"], "pre_hold" if first is None or t <= first else "post_hold",
                       "pre_geo" if geo is None or t <= geo else "post_geo"):
            phases[bucket].update(counts)
        sides[p].update(counts)
        occupied = counts["occupied"]
        totals["peak"] = max(totals["peak"], occupied)
        idle = (kind in ("MOVE", "SWAP") and not masks and not counts["announced"]
                and not a.get("captures") and not a.get("flips"))
        quiet = quiet + 1 if idle else 0
        crowded = crowded + 1 if idle and occupied >= 18 else 0
        totals["longest_quiet"] = max(totals["longest_quiet"], quiet)
        if quiet == 20:
            events["quiet20"].append(t)
        if crowded == 20:
            events["crowded20"].append(t)

    for p, c in sides.items():
        c.update(supply(log["setup"], static, p, [ledger.tiles[i] for i in ledger.deployed[p]]))
        c.update(won=int(winner == p), unresolved=int(not winner), no_attack=int(not c["play_capture"]),
                 no_offer=int(not c["offer_capture"]))
        for field in ("decisions", "offer_capture", "play_capture", "offer_gain", "play_gain", "enemy", "gained"):
            c["against_" + field] = sides[3 - p][field]
        other = sides[3 - p]
        c.update(removed=c["friendly"] + other["enemy"], converted=c["lost"] + other["gained"],
                 received=c["gained"] + other["lost"])
        totals.update(c)
    for name, counts in phases.items():
        counts["with_phase"] = 1
        for field in ("decisions", "offer_gain", "play_gain", "offer_capture", "play_capture"):
            totals[f"{name}_{field}"] = counts[field]
    totals["with_phase"] = 1
    phases["all"] = totals
    totals.update(no_capture=int(not totals["play_capture"]), no_removal=int(not totals["removed"]),
                  no_gain=int(not totals["play_gain"]), quiet20=int(bool(events.get("quiet20"))),
                  crowded20=int(bool(events.get("crowded20"))),
                  flat_cap=int(reason == "turn_limit" and not first), final_occupied=len(ledger.board))
    assert totals["decisions"] == totals["play_all"] == len(rows)
    assert totals["shared_graveyard"] == len(ledger.fifo) + totals["RECOVER_play_all"]
    assert totals["converted"] == totals["received"] == totals["gained"] + totals["lost"]
    assert totals["removed"] == totals["enemy"] + totals["friendly"]
    assert totals["intact_sites"] == totals["surviving_sites"] + totals["spoiled_sites"]
    assert totals["play_displaced_spoiled"] == totals["displaced_target_removed"] + totals["displaced_neighbor_removed"]
    assert totals["play_spoiled_gain"] == totals["play_intact_gain"] - totals["play_after_gain"]
    assert totals["lost_all_gains"] == totals["offer_intact_gain"] - totals["offer_after_gain"]
    assert totals["alt_spoiled_gain"] == totals["alt_intact_gain"] - totals["alt_after_gain"]
    if cell in ("Remove", "Neither"):
        assert not totals["gained"] and not totals["lost"]
    if cell in ("Flip", "Neither"):
        assert not totals["enemy"] and not totals["friendly"] and not totals["bans"]
    scores = [tuple((a - b) * (-1 if field == "preserved" else 1)
                    for field, a, b in zip(SCORES, state[1], state[2])) for state in states]
    leads, samples, material = {}, {}, {}
    for checkpoint in CHECKPOINTS:
        when = {"before_hold": first, "before_geo": geo}.get(checkpoint, checkpoint)
        if isinstance(checkpoint, str) and when is not None:
            when = max(when - 1, 0)
        if when is not None and when < len(scores):
            samples[str(checkpoint)] = scores[when]
            material[str(checkpoint)] = states[when]
        for i, score in enumerate(SCORES):
            for threshold in (1, 2):
                lead = lead_counts(scores, when, winner, i, threshold)
                if lead["observed"]:
                    for p in SEATS:
                        lead[f"p{p}_sum"] = states[when][p][i]
                    if winner:
                        lead["resolved"] = 1
                        lead["winner_sum"] = states[when][winner][i]
                        lead["loser_sum"] = states[when][3 - winner][i]
                leads[checkpoint, score, threshold] = lead
    game_id = f"{pair:02}-{order}-{spec['size']}-{spec['profile']}-{cell}"
    index = dict(id=game_id, spec=spec, cell=cell, condition=condition, reason=reason, winner=winner,
                 first=first, first_geo=geo, turns=len(rows), peak=totals["peak"], events=events,
                 scores=samples, material=material, winning=winning, history=ledger.history,
                 last_change=ledger.last_change,
                 sides={p: {k: v for k, v in c.items() if not k.startswith(("ADD_", "MOVE_", "SWAP_"))}
                        for p, c in sides.items()})
    return Game(pair, order, condition, totals, sides, phases, leads, index)


def ratio(n, d, factor=100):
    return n * factor / d if d else None


def jackknife(groups, num, den, factor=100):
    """One ratio or a linear contrast of ratios, deleting matched pairs jointly."""
    keys = sorted(groups[0][1])
    assert all(g.keys() == groups[0][1].keys() for _, g in groups)
    full, omitted = 0, [0.0] * len(keys)
    support = len(keys)
    for sign, group in groups:
        values = [(group[i][num], group[i][den]) for i in keys]
        n = sum(x for x, _ in values)
        d = sum(y for _, y in values)
        if not d:
            return None, None, None, 0
        support = min(support, sum(y > 0 for _, y in values))
        full += sign * n * factor / d
        if support > 1:
            for i, (x, y) in enumerate(values):
                omitted[i] += sign * (n - x) * factor / (d - y)
    if support < 2 or len(keys) != 40:
        return full, None, None, support
    # Delete-one cluster jackknife, t(.975, 39). Never clip at physical boundaries.
    mean = sum(omitted) / len(keys)
    half = 2.02269092 * math.sqrt(39 / 40 * sum((x - mean) ** 2 for x in omitted))
    return full, full - half, full + half, support


def metric_list():
    for measure in ("p1", "p2", "draw", "pattern_hold", "locked_out", "turn_limit", "elimination",
                    "repetition", "formed", "geometric", "no_capture", "no_removal", "no_gain",
                    "quiet20", "crowded20", "flat_cap"):
        yield measure + "_pct", measure, "games", 100
    for measure in ("decisions", "peak", "final_occupied", "longest_quiet", "announced", "replies",
                    "answerable", "unique_defense", "broken", "bans", "shared_graveyard", "discard",
                    "recovered_other", "redeployed", "braid_saved", "enemy", "friendly", "gained",
                    "lost", "alt_all", "only_costly", "mutual_required", "lost_all_gains"):
        yield measure + "_game", measure, "games", 1
    for measure in ("depth", "nodes", "occupied", "alt_all", "MOVE_alt_all", "SWAP_alt_all"):
        yield measure + "_mean", measure, "decisions", 1
    for n, d in (("first", "formed"), ("first_geo", "geometric"), ("defenses", "replies")):
        yield n + "_mean", n, d, 1
    for n, d in (("first_won", "formed"), ("formed_p1", "formed"), ("budget_hit", "decisions"),
                 ("answerable", "replies"), ("broken", "replies"), ("unsupported", "multi_starts"),
                 ("bans", "placements"), ("any_ban", "decisions"), ("took_costly", "only_costly"),
                 ("took_required", "mutual_required"),
                 ("took_cap_no_gain", "cap_no_gain"), ("mutual_required", "offer_capture"),
                 ("only_costly", "offer_capture"), ("lost_all_gains", "offer_intact_gain"),
                 ("alt_spoiled_gain", "alt_intact_gain"), ("alt_displaced_spoiled", "alt_displaced_intact"),
                 ("play_displaced_flip", "play_enemy_swap"), ("after_foreign", "after_sites"),
                 ("play_displaced_spoiled", "play_displaced_intact"), ("play_spoiled_gain", "play_intact_gain"),
                 ("spoiled_sites", "intact_sites"), ("offer_spoiled_gain", "offer_intact_gain"),
                 ("after_last_flip", "after_sites"), ("after_last_recover", "after_sites")):
        yield n + "_given_" + d, n, d, 100
    for key in (*EFFECTS[1:], *SWAPS[:5]):
        yield key + "_offers", "offer_" + key, "decisions", 100
        yield key + "_rate", "play_" + key, "decisions", 100
        yield key + "_take", "play_" + key, "offer_" + key, 100
        yield key + "_game", "play_" + key, "games", 1
    for group in ("clean", "clean_cap_gain", "clean_same", "clean_cap_gain_same"):
        for selected in ("clean_capture", "clean_flip", "any_gain", "other", "neither"):
            yield f"{group}_{selected}_pct", f"{group}_{selected}", group, 100
    for k in KINDS:
        yield k + "_game", f"{k}_play_all", "games", 1
        yield k + "_rate", f"{k}_play_all", "decisions", 100
    for phase in (*KINDS[:3], *PHASES[1:]):
        for effect in ("capture", "gain"):
            start = "decisions" if phase in KINDS else phase + "_decisions"
            yield f"{phase}_{effect}_offers", f"{phase}_offer_{effect}", start, 100
            yield f"{phase}_{effect}_rate", f"{phase}_play_{effect}", start, 100
            yield f"{phase}_{effect}_take", f"{phase}_play_{effect}", f"{phase}_offer_{effect}", 100
    for stage in (*STAGES, "redraft"):
        for n in (*SPECIALS, "normal", "normal_single", "normal_pairs", "hop_pairs", "pass_pairs",
                  "multi", "cost", "tail"):
            key = f"{stage}_{n}"
            yield key, key, "sides", 1
    for n in ("eleven_replaced", "seven_replaced"):
        yield n, n, "sides", 1


SIDE_FIELDS = ("sides", "won", "unresolved", "no_attack", "no_offer", "decisions",
               "offer_capture", "play_capture", "offer_clean_capture", "play_clean_capture",
               "offer_gain", "play_gain", "play_mutual", "play_own_only", "enemy", "friendly",
               "gained", "lost", "against_decisions", "against_offer_capture", "against_play_capture",
               "against_offer_gain", "against_play_gain", "against_enemy", "against_gained",
               "removed", "converted", "received",
               "eleven_replaced", "eleven_reordered", "seven_replaced", "seven_reordered")
SIDE_METRICS = (
    ("win_pct", "won", "sides", 100), ("no_offer_pct", "no_offer", "sides", 100),
    ("no_attack_pct", "no_attack", "sides", 100),
    *((field, field, "sides", 1) for field in ("enemy", "friendly", "gained", "lost", "against_enemy",
                                              "against_gained", "removed", "converted", "received",
                                              "eleven_normal_single", "eleven_zag")),
    *((prefix + event + "_" + stat, prefix + n + event, prefix + d, 100)
      for prefix in ("", "against_") for event in ("capture", "gain")
      for stat, n, d in (("offers", "offer_", "decisions"), ("rate", "play_", "decisions"),
                         ("take", "play_", "offer_" + event)))
)
PRESSURE = ("actor_supply", "opponent_supply", "both_supply", "actor_supply_only", "opponent_supply_only",
            "victim_source", "neighbor_source", "victim_only", "neighbors_only", "both_endpoints",
            "initiator_source", "plain_actor", "normal_actor", "victim_zag", "victim_bead",
            "neighbor_zag", "neighbor_bead",
            "zag", "bead", "actor_zag", "actor_bead", "opponent_zag", "opponent_bead", "bead_needed")
PHASE_FIELDS = ("with_phase", "decisions", "placements", "bans", "any_ban", "shared_graveyard",
                "discard", "RECOVER_play_all", "recovered_other", "redeployed", "enemy", "friendly",
                "gained", "lost", "braid_saved", "only_costly", "took_costly", "mutual_required",
                "took_required", "cap_no_gain", "took_cap_no_gain", "lost_all_gains", "intact_sites", "surviving_sites",
                "spoiled_sites", "target_removed", "neighbor_removed", "flip_no_positive",
                "gain_target_removed", "gain_neighbor_removed", "displaced_target_removed",
                "displaced_neighbor_removed",
                *(f"{p}edge_{s}" for p in ("", "intact_", "flipped_") for s in SIGNS),
                "announced", "replies", "answerable", "unique_defense", "defenses", "broken")
FORM_FIELDS = ("formations", "sites", "foreign", "flipped", "recovered", "redeployed", "last_draft",
               "last_flip", "last_recover", "with_foreign", "with_flipped", "with_recovered",
               "with_redeployed", "with_last_flip", "with_last_recover")
LEAD_FIELDS = ("games", "observed", "unresolved", "tie", "tie_draw", "below", "lead", "p1_lead",
               "lead_draw", "decisive", "win", "loss", "caught", "grew", "terminal", "live_decisive",
               "live_win", "p1_sum", "p2_sum", "resolved", "winner_sum", "loser_sum")
OUTCOMES = ("games", "p1", "p2", "draw", "pattern_hold", "locked_out", "elimination", "turn_limit",
            "repetition", "no_capture", "no_removal", "no_gain", "formed", "formed_p1", "first_won",
            "geometric", "quiet20", "crowded20", "flat_cap", "replacement_flip", "replaced_site")
PARTS = ("clean_capture", "clean_flip", "other", "neither")
CHOICE_FIELDS = (*PARTS, "any_capture", "any_gain", "hit_capture", "hit_gain", "hit_clean_capture",
                 "hit_clean_flip", *(f"{k}_{m}" for k in KINDS for m in PARTS))


def summed(counters):
    result = Counter()
    for c in counters:
        result.update(c)
    return result


def pool():
    return defaultdict(Counter)


class Study:
    def __init__(self):
        self.seen = set()
        self.blocks = defaultdict(pool)
        self.seats = defaultdict(pool)
        self.strata = defaultdict(pool)
        self.leads = defaultdict(pool)
        self.phases = defaultdict(Counter)
        self.lengths = defaultdict(list)
        self.gains = defaultdict(list)
        self.values = {}

    def add(self, g):
        name, i = g.condition, g.pair
        key = (name, i, g.order)
        if key in self.seen:
            raise ValueError(f"duplicate {key}")
        self.seen.add(key)
        self.blocks[name][i].update(g.totals)
        self.lengths[name].append(g.totals["decisions"])
        self.gains[name].append(g.totals["play_gain"])
        for phase, counts in g.phases.items():
            self.phases[name, phase].update(counts)
        for p, side in g.sides.items():
            # Take the matched seat on each natural baseline, not all natural opponents.
            roles = [f"P{p}"]
            if name.endswith((".natural", ".asymmetric")):
                roles.append("changed" if g.order[p-1] == "AB"[i % 2] else "intact")
            for role in roles:
                self.seats[name, role][i].update(side)
            if name.endswith(".natural"):
                for stage in ("deck", "eleven"):
                    for ring in (*SPECIALS, "bead+zag"):
                        n = sum(side[f"{stage}_{z}"] for z in ring.split("+"))
                        label = str(n) if n < 2 else "2+"
                        values = self.strata[name, stage, ring, label][i]
                        values.update({k: side[k] for k in SIDE_FIELDS})
                        for k in ("deck", "eleven", "deployed"):
                            values[k] += sum(side[f"{k}_{z}"] for z in ring.split("+"))
        for group, lead in g.leads.items():
            self.leads[(name, *group)][i].update(lead)

    def validate(self, pilot):
        if pilot:
            if not self.seen or any(i not in (0, 1) for _, i, _ in self.seen):
                raise ValueError("pilot expects pair 0 or 1 only")
        else:
            expected = {(n, i, o) for n in CONDITIONS for i in range(2, 42) for o in ("AB", "BA")}
            if self.seen != expected:
                raise ValueError(f"missing {sorted(expected - self.seen)}, extra {sorted(self.seen - expected)}")
        self.conditions = [c for c in CONDITIONS if c in self.blocks]

    def contrasts(self):
        for name in self.conditions:
            yield name, [(1, name)]
        for name in self.conditions:
            if "." in name:
                size, profile = name.split(".")
                base = f"{size}.natural"
                if name != base and base in self.blocks:
                    yield f"{name} - {base}", [(1, name), (-1, base)]
                small = "27." + profile
                if size == "54" and small in self.blocks:
                    yield f"{name} - {small}", [(1, name), (-1, small)]
            elif CONTROL in self.blocks:
                yield f"{name} - C", [(1, name), (-1, CONTROL)]
        if all(name in self.conditions for name in CELLS):
            for name in ("Remove", "Flip"):
                yield f"Neither - {name}", [(1, "Neither"), (-1, name)]
            yield "interaction", [(1, CONTROL), (-1, "Remove"), (-1, "Flip"), (1, "Neither")]

    def estimates(self):
        for name, terms in self.contrasts():
            groups = [(sign, self.blocks[key]) for sign, key in terms]
            matched = [{(i, order) for n, i, order in self.seen if n == key} for _, key in terms]
            if any(m != matched[0] for m in matched):
                continue  # Incomplete pilots only
            total = self.phases[terms[0][1], "all"]
            for label, num, den, factor in metric_list():
                estimate, lo, hi, support = jackknife(groups, num, den, factor)
                self.values[name, label] = (estimate, lo, hi)
                n, d = (total[num], total[den]) if len(terms) == 1 else (None, None)
                yield (name, label, num, den, factor, n, d, support, estimate, lo, hi)
        for size in (27, 54):
            for role in ("changed", "intact"):
                keys = [(f"{size}.{profile}", role) for profile in ("asymmetric", "natural")]
                if keys[0] not in self.seats:
                    continue
                for key in keys:
                    total = summed(self.seats[key].values())
                    for label, num, den, factor in SIDE_METRICS:
                        result = jackknife([(1, self.seats[key])], num, den, factor)
                        self.values[key, label] = result[:3]
                        yield ("/".join(key), label, num, den, factor, total[num], total[den], result[3], *result[:3])
                groups = [(1, self.seats[keys[0]]), (-1, self.seats[keys[1]])]
                for label, num, den, factor in SIDE_METRICS:
                    result = jackknife(groups, num, den, factor)
                    key = f"{size}.{role} - matched"
                    self.values[key, label] = result[:3]
                    yield (key, label, num, den, factor, None, None, result[3], *result[:3])

    def write(self, out, pilot=False):
        def table(file, header, rows):
            with (out / (file + ".csv")).open("w", newline="", encoding="utf8") as f:
                writer = csv.writer(f, lineterminator="\n")
                writer.writerow(header)
                for row in rows:
                    assert len(row) == len(header), (header, row)
                    writer.writerow(round(v, 6) if isinstance(v, float) else v for v in row)

        table("estimates", ("comparison", "metric", "numerator", "denominator", "scale", "n", "d",
                            "support_pairs", "estimate", "low", "high"), self.estimates())
        table("games", ("condition", *OUTCOMES, "median", "p90", "gain_p90", "gain_max", "top_decile_gains",
                        "total_gains"), self.game_rows())
        table("decisions", ("condition", "phase", "kind", "effect", "games", "games_with_phase",
                            "decisions", "kind_plays", "alternatives", "offered", "selected",
                            "offer_per100", "selected_per100", "take_pct", "per_game", "per100_kind"),
              self.decision_rows())
        table("prevention", ("condition", "phase", "kind", "surround", "unit", "intact", "after",
                             "prevented", "prevented_pct"), self.prevention_rows())
        table("phases", ("condition", "phase", *PHASE_FIELDS),
              ((n, p, *(self.phases[n, p][f] for f in PHASE_FIELDS))
               for n in self.conditions for p in PHASES))
        table("choices", ("condition", "phase", "choice", "decisions", "starts", *CHOICE_FIELDS),
              ((n, p, choice, c["decisions"], c[choice], *(c[choice + "_" + f] for f in CHOICE_FIELDS))
               for n in self.conditions for p in PHASES for c in (self.phases[n, p],)
               for key in CHOICES for choice in (key, key + "_same")))
        table("formations", ("condition", "stage", *FORM_FIELDS),
              ((n, stage, *(self.phases[n, "all"][stage + "_" + f] for f in FORM_FIELDS))
               for n in self.conditions for stage in ("announced", "before", "after")))
        sides = {(n, "all"): self.phases[n, "all"] for n in self.conditions}
        sides.update({k: summed(g.values()) for k, g in self.seats.items()})
        table("sides", ("condition", "side", *SIDE_FIELDS),
              ((*k, *(c[f] for f in SIDE_FIELDS)) for k, c in sides.items()))
        table("supply", ("condition", "side", "stage", "sides", *SUPPLY),
              ((*k, stage, c["sides"], *(c[stage + "_" + f] for f in SUPPLY))
               for k, c in sides.items() for stage in STAGES))
        table("pressure", ("condition", "side", "casualty", "tiles", *PRESSURE),
              ((*k, part, c[part], *(c[part + "_" + f] for f in PRESSURE))
               for k, c in sides.items() for part in ("enemy", "friendly")))
        table("shortages", ("condition", "stage", "ring", "bin", "pairs", "deck", "eleven", "deployed",
                            *SIDE_FIELDS, "offer_rate", "offer_low", "offer_high",
                            "capture_rate", "capture_low", "capture_high"), self.shortages())
        table("leads", ("condition", "checkpoint", "score", "min_lead", *LEAD_FIELDS,
                        "leader_win_pct", "low", "high", "decisive_pairs"),
              ((*key, *(c[k] for k in LEAD_FIELDS), *jackknife([(1, g)], "win", "decisive"))
               for key, g in self.leads.items() for c in (summed(g.values()),)))
        (out / "tables.md").write_text(self.summary(pilot), encoding="utf8")

    def game_rows(self):
        for n in self.conditions:
            lengths, gains = sorted(self.lengths[n]), sorted(self.gains[n])
            top = math.ceil(len(lengths) / 10)
            p90 = math.ceil(len(lengths) * .9) - 1
            yield (n, *(self.phases[n, "all"][f] for f in OUTCOMES), statistics.median(lengths),
                   lengths[p90], gains[p90], max(gains), sum(gains[-top:]), sum(gains))

    def decision_rows(self):
        for name in self.conditions:
            games = self.phases[name, "all"]["games"]
            for phase in PHASES:
                c = self.phases[name, phase]
                for kind in ("all", *KINDS):
                    prefix = "" if kind == "all" else kind + "_"
                    plays, d = c[prefix + "play_all"], c["decisions"]
                    flags = ("all",) if kind == "RECOVER" else EFFECTS
                    if kind in ("all", "SWAP"):
                        flags += SWAPS
                    for f in flags:
                        offered = c[prefix + "offer_" + f]
                        taken = c[prefix + "play_" + f]
                        assert 0 <= taken <= offered <= d
                        yield (name, phase, kind, f, games, c["with_phase"], d, plays,
                               c[prefix + "alt_" + f], offered, taken, ratio(offered, d), ratio(taken, d),
                               ratio(taken, offered), ratio(taken, games, 1), ratio(taken, plays))

    def prevention_rows(self):
        for name in self.conditions:
            for phase in PHASES:
                c = self.phases[name, phase]
                for kind in ("all", "ADD", "MOVE", "SWAP"):
                    prefix = "" if kind == "all" else kind + "_"
                    for target, before, after in (("gain", "intact_gain", "after_gain"),
                                                  ("displaced", "displaced_intact", "displaced_after")):
                        if target == "displaced" and kind != "SWAP":
                            continue
                        for unit in ("offer", "alt", "play"):
                            key = prefix + unit + "_"
                            initial, left = c[key + before], c[key + after]
                            assert left <= initial
                            yield (name, phase, kind, target, unit, initial, left, initial - left,
                                   ratio(initial - left, initial))

    def shortages(self):
        for n in self.conditions:
            if n.endswith(".natural"):
                for stage in ("deck", "eleven"):
                    for ring in (*SPECIALS, "bead+zag"):
                        for label in ("0", "1", "2+"):
                            key = n, stage, ring, label
                            g = {i: self.strata[key][i] for i in self.blocks[n]}
                            c = summed(g.values())
                            yield (*key, sum(v["sides"] > 0 for v in g.values()),
                                   *(c[k] for k in ("deck", "eleven", "deployed", *SIDE_FIELDS)),
                                   *jackknife([(1, g)], "offer_capture", "decisions")[:3],
                                   *jackknife([(1, g)], "play_capture", "decisions")[:3])

    def summary(self, pilot):
        lines = ["# " + ("Pilot only" if pilot else "Matched estimates") + " for #225 and #226", "",
                 "C is the 27.natural control in the factorial. All size.profile games use C rules. "
                 "Remove keeps removals only, Flip keeps flips only, Neither disables both. "
                 "The controls occur once.", "",
                 "Rates count events per 100 played decisions. Offers count starts with ≥1 qualifying "
                 "legal action. Take is the percentage of those starts where the player selected one. "
                 "Brackets give 95% intervals from deleting whole seed pairs. A dash marks an undefined "
                 "estimate. Sparse groups are inconclusive. See METHODS.md and estimates.csv for definitions "
                 "and denominators.", ""]

        def section(title, headers):
            lines.extend(["## " + title, "", "| " + headers + " |",
                          "|" + "---|" * (1 + headers.count("|"))])

        def row(*values):
            lines.append("| " + " | ".join(map(str, values)) + " |")

        def formatted(n, label, ci=False):
            v, lo, hi = self.values.get((n, label), (None, None, None))
            if v is None:
                return "—"
            if ci and lo is not None:
                return f"{v:.2f} [{lo:.2f}, {hi:.2f}]"
            return f"{v:.2f}"

        def combine(c, keys):
            return " / ".join(str(c[k]) for k in keys.split())

        section("Primary paired differences", "Disabled | Event | Offer Δ | Rate Δ | Take Δ (pp)")
        for name, treatment, event in (("Remove", "flips", "capture"), ("Flip", "removals", "gain")):
            row(treatment, event, *(formatted(name + " - C", event + "_" + stat, True)
                                    for stat in ("offers", "rate", "take")))
        lines.extend(["", "The interaction is Neither − Remove − Flip + C. It includes subsequent changes in "
                      "play, deployment and FIFO access. The two primary changes are rate differences.", ""])
        section("Factorial", "Cell | Actions | Mean board | Hold % | Cap % | Capture rate | Gain rate")
        for n in (*CELLS, "interaction"):
            row(n, *(formatted(n, k, n == "interaction") for k in
                     ("decisions_game", "occupied_mean", "pattern_hold_pct", "turn_limit_pct",
                      "capture_rate", "gain_rate")))
        lines.append("")
        section("Game outcomes", "Group | Games | P1 W/D/L | Hold / lock / cap / rep / elim | "
                "Length median / p90 | Peak mean | First Hold n / mean turn | Breakable / replies")
        for n, *data in self.game_rows():
            c = self.phases[n, "all"]
            row(n, c["games"], combine(c, "p1 draw p2"),
                combine(c, "pattern_hold locked_out turn_limit repetition elimination"),
                f"{data[-6]:g} / {data[-5]}", formatted(n, "peak_game"),
                f"{c['formed']} / {formatted(n, 'first_mean')}", combine(c, "answerable replies"))
        lines.append("")
        section("Tactical choices", "Group | Decisions | Capture offer / rate / take | Clean capture rate | "
                "Mutual rate | No-capture games | Gain offer / rate / take")
        for n in self.conditions:
            c = self.phases[n, "all"]
            values = [" / ".join(formatted(n, f"{e}_{stat}") for stat in ("offers", "rate", "take"))
                      for e in ("capture", "gain")]
            row(n, c["decisions"], values[0], formatted(n, "clean_capture_rate"),
                formatted(n, "mutual_rate"), c["no_capture"], values[1])
        lines.append("")
        section("Paired changes under C", "Contrast | Capture offer Δ | Capture rate Δ | Gain rate Δ | SWAP rate Δ")
        for name, terms in self.contrasts():
            if len(terms) == 2 and "." in name:
                row(name, *(formatted(name, k, True) for k in
                            ("capture_offers", "capture_rate", "gain_rate", "SWAP_rate")))
        lines.append("")
        section("Means per side", "Group | Bead / braid / zag in pool | In eleven | Deployed | "
                "Normal singles fixed / actual | Replaced | Cost")
        for n in self.conditions:
            if "." in n:
                rings = [" / ".join(formatted(n, f"{stage}_{s}") for s in SPECIALS)
                         for stage in ("deck", "eleven", "deployed")]
                row(n, *rings, " / ".join(formatted(n, f"{k}_normal_single") for k in ("static11", "eleven")),
                    formatted(n, "eleven_replaced"), formatted(n, "eleven_cost"))
        lines.append("")
        section("Asymmetric changes from matched natural seats",
                "Side | Win Δ (pp) | Capture rate Δ | Opponent capture rate Δ | Gain rate Δ | Opponent gain rate Δ")
        for size in (27, 54):
            for role in ("changed", "intact"):
                n = f"{size}.{role} - matched"
                if (n, "win_pct") in self.values:
                    row(f"{size} {role}", *(formatted(n, k, True) for k in
                        ("win_pct", "capture_rate", "against_capture_rate", "gain_rate", "against_gain_rate")))
        lines.append("")
        section("When clean captures and flips coexist",
                "Natural pool | Offers required | Starts | Clean capture / flip / other / neither | "
                "Any gain | Hit common ID via capture / gain")
        for n in (CONTROL, "54.natural"):
            c = self.phases[n, "all"]
            if not c["games"]:
                continue
            for group in ("clean_cap_gain", "clean_cap_gain_same", "clean", "clean_same"):
                row(n, group, c[group], " / ".join(str(c[group + "_" + k]) for k in PARTS),
                    c[group + "_any_gain"], combine(c, f"{group}_hit_capture {group}_hit_gain"))
        lines.extend(["", "clean_cap_gain accepts any beneficial flip. clean requires a clean flip. "
                      "The suffix same restricts both offers to a common opposing tile.", ""])
        section("Surrounds prevented by removals", "Natural pool | ADD bans / placements | "
                "Starts losing every gain / eligible | Legal actions losing a gain / eligible | "
                "Chosen actions losing a gain / eligible | Displaced target / neighbor removed")
        for n in (CONTROL, "54.natural"):
            c = self.phases[n, "all"]
            if c["games"]:
                row(n, *(combine(c, keys) for keys in
                         ("bans placements", "lost_all_gains offer_intact_gain", "alt_spoiled_gain alt_intact_gain",
                          "play_spoiled_gain play_intact_gain", "displaced_target_removed displaced_neighbor_removed")))
        lines.extend(["", "Eligibility requires an intact surround of an enemy after legal placement or displacement. "
                      "The last column counts spoiled hostile SWAP surrounds on chosen actions.", ""])
        section("Winning sites and quiet runs", "Group | Sites after reply | Foreign before / after | "
                "Last changed by flip / recovery | Quiet ≥20 | Crowded and quiet ≥20 | Cap without Hold")
        for n in self.conditions:
            c = self.phases[n, "all"]
            row(n, c["after_sites"], combine(c, "before_foreign after_foreign"),
                combine(c, "after_last_flip after_last_recover"), c["quiet20"], c["crowded20"], c["flat_cap"])
        lines.extend(["", "Sites count the union of the winning exact masks. Quiet and crowded columns count games. "
                      "These are exploratory screens for stalled play.", ""])
        section("Lead associations", "Group | Checkpoint | Score | Observed / games | Tied | "
                "Leader W/D/L | Decisive leader win %")
        for (n, when, score, threshold), group in self.leads.items():
            if n not in (CONTROL, "54.natural", "Flip") or score == "board" or threshold != 1:
                continue
            c = summed(group.values())
            label = "leader"
            self.values[(n, when, score), label] = jackknife([(1, group)], "win", "decisive")[:3]
            row(n, when, score, combine(c, "observed games"), c["tie"], combine(c, "win lead_draw loss"),
                formatted((n, when, score), label, True))
        lines.extend(["", "Draws remain unresolved. Fixed checkpoints require the game to reach that action. "
                      "Pre-threat snapshots require the threat to occur. These are descriptive associations.", ""])
        return "\n".join(lines)


def run(source, out, pilot):
    from stream import read

    if not __debug__:
        raise RuntimeError("analysis requires Python assertions")
    study = Study()
    out.mkdir(parents=True, exist_ok=True)
    buffer = io.BytesIO()
    with gzip.GzipFile(mode="wb", fileobj=buffer, compresslevel=4, mtime=0) as f:
        for record, rows, static in read(source):
            game = analyze(record, rows, static)
            study.add(game)
            f.write(json.dumps(game.index, sort_keys=True, separators=(",", ":")).encode() + b"\n")
    study.validate(pilot)
    study.write(out, pilot)
    (out / "games.jsonl.gz").write_bytes(buffer.getvalue())


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("archive", type=Path)
    parser.add_argument("out", type=Path)
    parser.add_argument("--pilot", action="store_true")
    args = parser.parse_args()
    run(args.archive, args.out, args.pilot)
