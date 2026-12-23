# RFC 001-001-010: Combined draft caps and `--ruleset capture-simple`

Opt-in on top of Capture E and extremum channels (`#125`). Live defaults,
the `capture-e` comparator, and old replay semantics stay additive with an
unlimited per-color bench.

## Over the board

Both players still get the same mixed 27-tile collection (ring-count
weights 10/3/1). When a per-color cap is on, the deal is sampled with
**zero color drift** so an 11-tile bench can actually exist. P2 can still
take a palette permutation (`--mirror-palette permute`).

Draft 7 secretly, reveal, then extend by 4 to a public bench of 11.
Those 11 tiles must satisfy every cap **at the same time**:

| Cap | Limit | How it is counted |
|---|---|---|
| Total rings | ≤ 17 | every ring slot |
| One color | ≤ 5 | every ring slot, across zag, braid, bead, *and* normal |
| Zag / braid / bead | ≤ 6 each | ring slots (a 3-braid is 3 of 6) |

Duplicate rings on the same tile count individually. Emblems consume
**no** color slots and there is **no cost cap**. A 7 that cannot extend to
a legal 11 is rejected; the picker never relaxes a cap or replaces a
revealed 7. RECOVER during play may take the bench over a draft cap.

The rest is Capture E: three opening ADDs apiece while legal, triangle
discards opposing casualties and graveyards own, circle graveyards
opposing and discards own, CLAIM routes as triangle, unlimited RECOVER of
the oldest shared tile, single actions, first to 5 opponent captures with
a strict lead, 200-turn adjudication. Extremum (`#125`) keeps one winning
effect per contact.

`--ruleset capture-e` is unchanged (additive, color cap 0). The deck-only
comparison is `--ruleset capture-e --bench-color-ring-cap 5 --bench-ring-cap 17`.

## Play

```bash
cargo run --no-default-features -p apa-kan -- --ruleset capture-simple
```

Twin deal:

```bash
cargo run --no-default-features -p apa-kan -- \
  --ruleset capture-simple --mirror-palette permute
```

Deck-only (additive scoring, combined caps):

```bash
cargo run --no-default-features -p apa-kan -- \
  --ruleset capture-e --bench-color-ring-cap 5 --bench-ring-cap 17
```

`--bench-color-ring-cap 0` restores unlimited-per-color. Missing JSONL
`bench_color_ring_cap` still replays as 0.
