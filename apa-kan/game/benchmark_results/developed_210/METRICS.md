# Developed comparison · recording and analysis contract

## Input

Run the branch validator first. Its job includes reconstructing the seeded draft, checking the cell and build, replaying the ordered actions including legal choices and resolved masks, and checking the trace and recording digests. The Python report is a second check on the aggregated observations.

Supply one or more UTF-8 JSONL files, optionally gzipped. Each line is one complete object with these fields.

| Field | Required value |
|---|---|
| `cell` | String `C`, `D`, `E` or `F` |
| `palette` | String `standard` or `permuted`, the latter with P2's palette permuted |
| `log` | Core GameLog including seed, rules with mirror_palette, setup, opening, both collection fingerprints, pattern_masks_fp, populated actions with search stats, end and final_state |
| `telemetry` | Array with one object in the same order for every log action, including the last |
| `lock` | Null unless locked_out, then the stranded player's diagnostics below |

Use the usual GameLog convention for omitted zeroes and empty arrays. Populate the acting piece for ADD/MOVE/SWAP, the SWAP partner, search_nodes, mm_depth, capture events with destinations, flips, exact Hold masks on every announcement and surviving hits at the end. Search truncation and fallback flags may be omitted when false. Action numbers are one-based. Use the same zero-based node IDs and bench indices as the recording. Seats are 1 and 2.

### Decision diagnostics

Every telemetry object contains the following fields. Capture them **before** applying the chosen action. For `lock`, evaluate the same fields after resolution with the loser to act and the terminal flag cleared on a scratch copy. Include opening obligations, return history, benches, the shared FIFO and current owners. A terminal status would spuriously disable every candidate.

| Field | Type | Definition |
|---|---|---|
| `add_options` | integer | Number of otherwise possible placements, bench entries × unoccupied own home sites, **including** suicide bans |
| `suicide_bans` | integer | Placements among those rejected by this cell's suicide rule, including its simultaneous enemy-removal exception |
| `owned_multi` | integer | Count of currently owned origins with at least two physical rings |
| `unsupported` | integer | Among owned_multi, number failing this cell's MOVE support predicate |
| `support_lost` | integer | Among unsupported, number that would pass C support on that same board |
| `lost_actions` | array | One example per kind of C-legal ADD or MOVE currently illegal in this cell, empty if none |
| `defenses` | integer | Number of legal replies breaking every pending exact mask, zero without an incoming Hold. Omit in lock |
| `sites` | array | Scored receiving sites for the **chosen** action as below. Omit in lock |

Measure support even if opening, path or return restrictions independently block a MOVE. For lost_actions compare complete legal action sets at the same turn start with the same bench order. Use the first example of each kind in C generation order. Record the fields `kind`, `bench_index`, `to` for ADD and `kind`, `from`, `to` for MOVE. Supply the literal uppercase strings ADD and MOVE. This array flags positions that lose at least one legal action of each kind. It does not enumerate all lost choices.

### Contact diagnostics

After placement or displacement and **before any removal, routing or flip**, enumerate every occupied receiving site evaluated locally. For SWAP take the union of the two neighborhoods including both destinations. Include survivors, count one row per site even at the center and keep the entire occupied board for scoring. For RECOVER use an empty array. Use the same snapshot and physical rings for each channel comparison, even when a counterfactual action would be illegal.

| Field | Type | Definition |
|---|---|---|
| `node`, `owner` | integers | Receiving site and its owner at the snapshot |
| `enemies` | integer | Distinct occupied adjacent sites with different owners, even beyond the removal set or about to die |
| `ordinary` | boolean | No zag or bead ring on the receiving tile or **any** occupied neighbor, irrespective of hits or owners |
| `failure` | boolean | At least one enemy arc with active normal failure or active unsatisfied braid in raw D, before gate, ties or extrema |
| `c`, `d`, `e`, `f` | booleans | Whether this tile is removed under each cell's full channels, including threshold and Crescent exception |
| `no_penalties` | boolean | Would this tile die with only this cell's new normal and braid failures suppressed? Equal to c in C/D/E. In F, both ordinary matches and failures emit zero |

The snapshot comparison is a local scoring diagnostic. It cannot predict subsequent paths, changed choices or draft strength. For F, compare C to no_penalties to isolate withdrawing matches first, then no_penalties to F to isolate enabling penalties with matches off. This ordered decomposition assigns interactions to the second step. Bead, zag, Zs and all thresholds remain active throughout.

## Reproduction

From this directory with Python 3.10 or later, after validating each input file, run

```sh
python3 -B -m unittest test_summarize
python3 summarize.py --smoke smoke.jsonl.gz --json smoke.json > SMOKE.md
python3 summarize.py scored.jsonl.gz --json comparison.json.gz > TABLES.md
```

Pass multiple files as positional arguments if needed. Scored seeds are 90400 through 90499, each in all eight cell/palette combinations. Smoke uses only 90300. Default reporting rejects missing, duplicate and foreign IDs. During an interruption, add `--partial` to include only complete eight-game seed blocks. The JSON lists missing IDs and excluded records. An interrupted subset can favor fast games. Resume missing IDs and regenerate the final report without that option.

## Units and interpretation

The JSON contains `manifest`, unique matched-draft counters in `draft_totals`, cell and palette `groups`, `paired` contrasts, a `candidates` index and one compact `games` entry per recording. Within groups, `counts` are totals. `per_game` divides each total by games. `rates` use the specific denominators below and `distributions` include the contributing game count. An absent family count is zero. Null indicates that an estimate or interval is unavailable.

### Outcomes and uncertainty

- W/D/L is from P1’s seat. P1’s decisive rate is W/(W+L). Terminal reasons are mutually exclusive. Lockout and elimination are separate from Hold even when a new claim awaits a reply. A palette change permutes P2’s colors and leaves seats fixed.
- The 95% Wilson score interval uses the number of decisive games within one palette. For pooled results, let w be the number of decisive games per seed. Use the same observed W/(W+L) with effective size (sum w)² / sum(w²). This approximates perfect within-seed correlation for the interval, so duplicating the same decisive outcome across palettes adds no independent precision.
- Each paired estimate subtracts the right cell from the left for the same seed and palette IDs. Count differences are differences in per-game means. Rate differences subtract ratios of totals, so each cell contributes its observed denominator. For example, the broken-Hold comparison retains both cells' respective reply counts. Conditional means for first formation and lockout use only games reaching that event. Use `rates.mean_formation` and `rates.mean_lock_turn` for those conditional means. The underlying count fields sum event times with zero contribution from other games.
- Approximate 95% intervals use the paired delete-one-seed jackknife. For K seeds, form K estimates dropping the same seed in both cells, including both palettes when pooled. Multiply the sum of squared deviations from their mean by (K−1)/K. The full estimate ± 1.96 times the square root of this variance is the reported interval. A zero denominator gives no estimate. A single seed, an undefined deletion or zero observed variation gives no interval. JSON rate differences are fractions. Markdown outcome differences are percentage points.
- Intervals describe seed variation under the fixed drafts and search policy. Rare events, interrupted samples and multiple exploratory contrasts warrant caution. These games cannot establish human preferences or generalize to variant-specific drafting.

### Progress, replies and search

- An action is one completed player turn, including opening ADDs and RECOVER. P90 is nearest rank. Occupancy counts tiles after simultaneous removals and flips. Peak outside counts sites outside the **current** owner's home. The two maxima can occur on different actions. `by_turn` averages across games reaching the indicated action, including terminal positions.
- First formation is the first action announcing at least one pending mask. Its distribution excludes games without an announcement. A claiming action creates one episode regardless of mask count. Only a completed reply counts as answered. Breaking every announced mask counts one broken Hold. A winning reply leaves at least one original mask intact. A new claim without a subsequent action is a no-reply ending. A breakable episode had at least one legal breaking reply, unique means exactly one and unique played means that reply was chosen.
- Family totals separately count every announced mask, games won with exactly one distinct surviving family, and every surviving mask. JSON `multi` counts each multi-family win once under its sorted family combination. No second terminal announcement is inferred from the winner.
- A quiet run contains consecutive MOVE or SWAP actions without a removal, flip, new announcement or Hold answer. Each game contributes its longest run, including zero. Quiet play can advance a formation. Inspect the moves before calling it a stall.
- Mean search depth divides the sum of completed minimax depths, including zero, by all actions. Node hits count decisions reaching at least 33,000 nodes. Truncations and fallbacks use the separately logged flags. Report draft setup counters once per seed/palette via C. Any setup failures before a game was recorded belong in the run manifest and must be reported separately.

### Material and channel effects

- One casualty is one actual removal, including a recovered piece removed again. Count owners at the snapshot, also splitting friendly and hostile relative to the player acting. Capture actions have at least one casualty of either side. Enemy removed, multi and mutual count actions with an opposing casualty, at least two casualties, and casualties of both owners respectively. A repeated mutual game contains at least two mutual actions. An early mutual game has one in actions 1–12. An early exchange has two consecutive actions within 1–12 each removing at least one opposing tile. The latter two game counts may overlap.
- ADDs losing friends include simultaneous trades. Flips are individual ownership changes. To FIFO and discarded count removal events by destination. Final FIFO is the remaining shared pile counted once per game. RECOVER consumes one oldest entry.
- Ordinary actor counts casualties on actions initiated by a normal/braid-only tile, including the initiator of a SWAP. No incident zag/bead counts actual casualties meeting the stricter `ordinary` contact flag. Neither criterion implies the other. Coordinated counts opposing casualties meeting that flag with at least two adjacent enemies that would survive under C.
- Actual/C compares the chosen cell’s removals to the C removal set on its own snapshots. Extra and lost are the respective set differences. The extra friendly rate counts actions removing at least one additional friendly tile per ADD/MOVE/SWAP. Penalty effect counts actual casualties surviving in `no_penalties`. F match effect counts casualties in `no_penalties` surviving in C. These two effects sum to the total additional casualties in F.
- E’s gate rate divides receivers with at least two distinct enemies by receivers with at least one. Its activation rate divides receivers with a raw enemy failure and at least two enemies by all receivers with a raw enemy failure. Count each site once per contact action regardless of parallel arcs or number of failures. E beyond C counts removals added by gated pressure. Exactly two isolates the threshold cases. Saved vs D counts removals avoided by excluding one-enemy pressure. These diagnostics hold the board fixed. They do not simulate deleting or placing a second attacker.

### Availability, openings and lockouts

- ADD bans and support failures divide the respective counts by `add_options` and `owned_multi` over played starts only. Support loss compares against C on each identical position. `free_*` counts exclude starts forcing an ADD. Lost ADD/MOVE starts count decisions with at least one lost choice of each kind, allowing overlap.
- A stall is a played turn with fewer than three prior ADDs by that player and zero legal ADDs. The denominator is played turns still owing an ADD. Stalled games count at least one such turn. Unfinished openings count games ending before both sides complete three ADDs. Opening differences compare up to the first six actions, the scheduled opening length. A different choice, removal, flip or terminal result suffices. The first differing action is indexed from one. This measure combines decisions and changed resolution, with no credit for search value differences alone.
- Lock timing is the last completed action. Still owed counts lockouts where the loser has completed fewer than three ADDs. Lockout material means at least one own board or bench piece. Board and bench columns count the loser’s tiles. The first applicable ADD obstacle is empty bench, full home or every placement suicide-banned. Unsupported/lost counts stranded origins failing support and the subset newly failing vs C. The JSON also counts positions with no own board tile or all own tiles unsupported. C escape indicates at least one C-legal ADD or MOVE in that exact locked position. These diagnostics overlap and do not establish a unique cause.

## Selecting traces

The generated table chooses one eligible game per cell and event closest to that cell’s pooled median length, breaking ties by seed then standard before permuted. It reports the first qualifying action, except that quiet starts use the earliest longest run of at least 12 and locks use the last completed action. The JSON index retains all qualifying game IDs, including shorter quiet runs. For any ID read the corresponding outer record and compare the same seed and palette in C. A matched draft alone does not imply the later board is identical.

For review, inspect a coordinated enemy casualty and its surrounding sites, a mutual trade or two-turn exchange, an opening stall or lockout, a long quiet run and a successful defense. Compare the preceding position, chosen actions, exact surviving masks and subsequent outcomes. Include dates or hashes linking the recording set and the validation record. For F, prefer a `C_played_lost_ADD` or `C_played_lost_MOVE` witness. Here the paired games agree until C actually plays the action listed as unavailable in F. If absent, a `lost_ADD` or `lost_MOVE` witness proves a local legality change on F’s position. Show its telemetry example and distinguish it from the line played by C. Do not infer player enjoyment or recommend automatic promotion from the counts.
