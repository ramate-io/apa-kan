# RFC 001-001-011: Extinction — restore both marks by the end of your reply

Opt-in on top of capture-simple (`#126`) and two-phase turns (`#128`).
Live defaults, `capture-e`, `capture-simple`, `--turn-mode single`, and
historical replay stay unchanged.

## Over the board

Deal and draft the same mixed 27 → 7 + 4 as capture-simple, including
every cap. An Extinction bench must allow three home-diamond ADDs that
leave **at least one friendly circle and one friendly triangle** on the
board. Caps are never relaxed. If a supplied setup cannot do that, the
position is invalid — not an automatic loss.

P1 and P2 still alternate one ADD each, three times, even under
`--turn-mode two-phase`. No RECOVER, skip, free movement, or Extinction
verdict during that opening. Count surviving tiles: a mark that dies
during setup does not count.

After the opening, look only at **currently owned board tiles**. Bench,
graveyard, and history do not count. A surround flip changes who owns
the tile.

If you start a turn with both marks, there is no restoration check that
turn. If you voluntarily lose the last of a mark, the deadline is your
**next** turn. Removing the opponent's last mark never wins by Extinction.

If you start deficient (missing a circle, a triangle, or both), you have
this one reply. After every effect, you must own **both** marks. Restoring
a circle by losing the last triangle fails. Starting with neither still
gives one reply. ADD, a surviving flip, or any other legal effect may
restore a mark. RECOVER only returns a tile to the bench.

Under two-phase, an ADD during prep can restore a mark, but it must still
be there after the mandatory MOVE/SWAP. Movement itself can restore
through a flip. Never end the rescue halfway. No RECOVER → ADD.

A failed reply awards the opponent **Extinction**, even if they are also
missing a mark. No legal reply while deficient is Extinction, flagged as
no-reply. Losing choices stay legal.

## Play

```bash
cargo run --release --no-default-features -p apa-kan -- \
  --ruleset extinction --turn-mode single

cargo run --release --no-default-features -p apa-kan -- \
  --ruleset extinction --turn-mode two-phase
```

The HUD shows remaining circles/triangles (`P1 1c/0t`) and a plain
`restore both marks` instruction when the obligation is live.
