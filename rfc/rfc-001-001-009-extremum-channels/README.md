# RFC 001-001-009: Extremum edge resolution

Opt-in experiment on Capture E (`--ruleset capture-e --channel-mode extremum`).
Live defaults, existing presets, and old replay semantics stay additive.

## Over the board

Each contact between two tiles still computes the usual four channels
(normal, bead, braid, zag) with the usual in-channel rules: exact braids
including one-slot braids, failed braid cost 1, independent beads, SUM zag
hits, ordinary normal mismatch 1, and emblems (including the
receiver-only Two Zag Zs bonus).

Then **keep one number**:

1. Look at the match candidates. `M` is the largest of normal match, bead
   match, braid match (or 0 if none).
2. Look at the mismatch candidates. `X` is the largest of normal hitch,
   bead unmatched, failed braid, zag (or 0 if none).
3. If `M` is bigger, the contact is **match M**. If `X` is bigger, the
   contact is **mismatch X**. If they are equal — including a 2-vs-2 or a
   1-vs-1, or nothing on either side — the contact is **dead**.

Never add two matches together. Never subtract the loser. A mixed bead
that both matches and misses can put 1 on each side; that is a dead
contact unless some other channel is larger.

Score those resolved numbers along the usual arcs. The two petals between
the center and an inner-ring node still each count once. A tile is
overwhelmed when total mismatch is at least `max(rings, total match)`
(Capture E's minus-rings rule). Crescent Moon and local capture timing
are unchanged.

MOVE support at the origin counts **unique friendly neighbors** that give
the mover a strictly positive resolved match. A tied or losing match is
not support. Need `1 + support >= rings`.

## Worked contacts

| Match candidates | Mismatch candidates | Result |
|---|---|---|
| 1, 1 | 1 | dead |
| 1, 1 | 2 | mismatch 2 |
| 2, 1 | 1, 1 | match 2 |
| 3 | 1, 2 | match 3 |
| none | 1, 1, 1 | mismatch 1 |
| 2 | 2 | dead |

A match of 3 beating a mismatch of 2 is **3 match**, not 1. Equal winners
on one side count once.

Symmetric contacts agree. Two Zag Zs is receiver-specific: resolve once
per receiving endpoint, and the HUD marks the affected end when the two
sides disagree.

## Why not independent-max

Independent-max keeps **both** the strongest match and the strongest
mismatch. A 1-match next to a 1-hitch still scores `(1, 1)` and still
counts as MOVE support. Extremum turns that into a dead contact. Capture,
CLAIM, legality, previews, support, search, HUD, and replay all share
`EdgeChannels::extremum_score`. The older `gain_score` /
`matched_support` paths stay as they are for additive and independent-max
so historical logs do not change.

## Play

```bash
cargo run --no-default-features -p apa-kan -- \
  --ruleset capture-e --channel-mode extremum
```

Original 27-tile mixed collections, first-to-five, Capture E graveyard.
No deck changes and no new win conditions.

Deterministic renders of a positive tie and a winning extreme:
[`extremum_tie_and_extreme.png`](../../apa-kan/game/screenshots/extremum_tie_and_extreme.png),
[`extremum_positive_tie.png`](../../apa-kan/game/screenshots/extremum_positive_tie.png),
[`extremum_winning_extreme.png`](../../apa-kan/game/screenshots/extremum_winning_extreme.png).
