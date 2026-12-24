# Pattern Maker on Rosette 8

Both players use the same six patterns, shown before drafting. Finish a turn owning every site of a pattern, then keep those sites through your opponent’s entire reply. Any one surviving pattern wins, even if the reply completes a pattern for your opponent. If you complete several, all are in play. Replacing a lost site with a different site in the same pattern family cannot save a claim.

Check ownership after captures and flips. The pieces can change, and their colors, rings and marks do not matter. Extra occupied sites are fine. A pattern your opponent gives you must still be yours at the end of your own turn before the hold begins.

**Your home cannot count.** Discard the whole pattern if even one required site is in your home. P1’s home is 17, 18, 19, 20. P2’s is 5, 6, 7, 8. You can use every site in your opponent’s home.

## Reading the shapes

All runs can wrap around. A printed circle is one of the eight petals. To skip the center, join the two sites next to 0 and count around the remaining six. The inner ring connects the eight neighbors of 0. Each shoulder lies between two neighboring outer tips.

| Book | Pattern | Sites to own | P1 example |
|---|---|---|---|
| I · Classic | Crescent | Four consecutive sites on one printed circle, skipping 0 | 1, 2, 4, 7 |
| II · Developed | Long Crescent | Five consecutive sites on one printed circle, including 0 | 0, 1, 2, 4, 7 |
| Both | Twins | Skip 0 on one printed circle. Take two, skip one, take two, skip one | 1, 4, 7, 9 |
| Both | Crown | Three consecutive outer tips and the inner site under the middle tip | 3, 4, 7, 24 |
| I · Classic | Braid | Three consecutive outer tips and either shoulder between them | 2, 4, 7, 24 |
| II · Developed | Double Triangle | Three consecutive outer tips and both shoulders between them | 2, 4, 5, 7, 24 |
| Both | Wheel | Four consecutive inner sites | 1, 3, 6, 9 |
| Both | Fan | The center and three consecutive inner sites | 0, 1, 3, 6 |

In Classic, the Long Crescent example still counts as a Crescent because you own 1, 2, 4 and 7. The Double Triangle example gives you two Braids, one with shoulder 2 and one with shoulder 5. Losing either shoulder leaves the other Braid intact. In Developed, losing either shoulder breaks that Double Triangle.

## Draft and play

Start from the same 27 tiles. Pick seven in secret, reveal both benches and add four each. Keep at most 17 rings, five per color across types and six of each special type. Count duplicate rings. These limits end with the draft.

Alternate turns, starting with P1. Each player must add their first three pieces at home while a legal placement exists. After that, choose one action per turn.

- **Add** a tile on an empty home site. A tile that dies on arrival must also remove an enemy.
- **Move** exactly the distance shown by your marks. Singles move alone. Doubles need one supporting friendly neighbor at the origin, triples need two. A neighbor supports if its strongest match at your tile equals or exceeds its strongest mismatch. Neutral counts. Two links to the same neighbor count once here.
- **Swap** an ordinary single-ring tile with an adjacent piece. You cannot immediately swap the same pair back. Neither participant can return to a site it left in the last two actions, even after a flip.
- **Claim** any overwhelmed tile on the board, using triangle routing.
- **Recover** the oldest tile from the shared graveyard onto your bench, under your ownership.

Check captures locally after landing. Triangles discard opposing casualties and put friendly ones in the graveyard. Circles reverse this. A tile surrounded on every side by opposing tiles flips after removals.

## Reading contacts

Normal matches score one. Exact braids score their length. Matching beads score one total, while each unmatched bead and each hitting zag add one mismatch. Two Zag Zs adds one to a hitting zag channel at its own endpoint. Active failures of normal and braid channels each cost one in A and B, zero in C.

- **A · additive** keeps every match and mismatch.
- **B · extremum** keeps just the stronger of the largest match and largest mismatch at full strength. Ties are neutral.
- **C · reduced-extremum** uses B after dropping the two failure costs.

Sum the retained values over all links, counting the two parallel links to the center separately. A tile falls if mismatches reach both its ring count and its match total. With just one occupied neighbor, the Crescent emblem requires strictly more pressure. After checking any older Hold, a player without tiles on the board, bench or in the shared pile loses. Mutual elimination draws. A player with no legal action loses. Three identical playable positions or 200 turns are a draw.
