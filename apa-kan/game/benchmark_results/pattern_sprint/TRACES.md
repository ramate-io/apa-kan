# What the positions let players do

The initial examples come from the [480-game screen](screen.tar.gz). For example, I-C · permute · 50300 is `screen/I-C/permute/50300.jsonl.gz`. Beside each game, read `50300.trace.jsonl.gz` for one line per turn, starting at 1. The trace gives options **before** the action and board, captures and claims **after** it. ADD indices are zero-based bench positions.

The counts cover all games. The ordinary cases are those nearest each finalist’s screening median, breaking ties by lower seed then alphabetical palette. Adverse cases include the longest quiet runs, busiest trade windows and turns with stranded pieces. Other positions illustrate legal choices, not a random sample or evidence of player intent. The [review script](review.py) identifies candidates using the [published definitions](README.md).

## Ordinary games and misdirection

**I-C · permute · 50304, turns 49–52.** In this 52-turn game P1 adds bench tile 2 to 18. Both that tile and P2’s center piece fall. P2 recovers. P1 moves 12→23, arming Braid on {4,22,23,24}. None of P2’s 13 actions breaks it. After MOVE 10→8, P1 wins. Counterplay had to come before the announcement.

**II-C · permute · 50310, turns 50–65.** This 65-turn game has two credible routes on {3,22,24} at turn 50. P2 can MOVE 6→18 for Twins or SWAP 6→0 for Long Crescent. Both were tested by applying legal actions through all effects. P2 instead swaps 24→2. After P1’s 1→21 Long Crescent, P2’s SWAP 6→0 at 52 simultaneously breaks it and arms the other Long Crescent. P1 answers 12→0. P2 tries Twins via MOVE 12→18 at 56, broken by SWAP 20→22. The eventual winner is Crown {1,4,22,24} via 19→22 on 64. P1’s 15→11 removes two tiles but leaves the Crown intact. The same outer sites supported three different plans.

**I-C · permute · 50300, turns 67–74.** With {8,10,14}, P1 could legally play 15→13 for Crescent or 18→16 for Twins. P1 takes Crescent and P2 finds the only defense, SWAP 7→8. A second Crescent falls to 8→10. At 73 P1 switches to Twins by moving 13→10. P2’s only saving move, 4→0, removes the pieces on 0 and 16. The switch was real but unsuccessful. Counting every three-site overlap as a fork would overstate these choices.

## Redirection, forced replies and initiative

**II-C · permute · 50300, turns 71–78.** SWAP 13→11 flips site 9 and arms Fan {0,9,12,16}. SWAP 6→0 is the only defense in nine legal actions. After 9→10 and 0→15, SWAP 11→13 arms Twins {6,10,13,16}. P2 again finds the only saving response, SWAP 15→13. MOVE 10→9 now completes Wheel {6,9,12,16}, retaining three sites from Fan. None of four replies breaks it. RECOVER ends the game for P1.

**I-C · standard · 50326, turns 47–50.** P1 ends turn 47 with Crescent and Braid sharing sites 4, 23 and 24. Of 19 replies only SWAP 5→4 breaks both. That same reply arms P2’s Crescent. SWAP 24→4 reverses the threat again, giving P1 Twins. P2 breaks it with 2→4. This is a genuine exchange of initiative. The original two masks count as one answered episode.

## Stagnation, trades and lockout

- **I-B · standard · 50303, turns 89–200.** After ADD to 7, the tiles on {6,7,8,16,20,24} stay fixed through 112 actions without a removal, flip or claim. Both benches retain five pieces. P1 moves 15→14, P2 12→1. Near the end P1 shuttles 12→21 then 21→1, and P2 finishes 19→17. Only 41 distinct visible tile layouts occur from the end of 88 to 200. Temporary restrictions and side to move distinguish positions. The fortress lasts until the turn cap.
- **I-C · permute · 50324, turns 181–200.** Both benches and the FIFO are empty through a 15-action quiet stretch from 2→6 through 4→6. Only site 8 stays fixed. At 196 SWAP 13→11 removes P1’s tile on 13, enabling RECOVER. A late ADD at 18 and SWAP 11→13 still leave a 200-turn draw. This is mobile stagnation.
- **I-C · permute · 50325, turns 28–39 and 88–90.** Five removal turns in twelve. MOVE 5→0, SWAP 8→10 and MOVE 0→20 cause five casualties in three turns. MOVE 20→15 and ADD to 8 cost four more by turn 38. At 89 only RECOVER remains. After SWAP 0→16 P1 has two unsupported pieces, two bench tiles and two open home sites, but every ADD is suicidal. Lockout wins for P2.
- **II-C · standard · 50303, turns 31–53.** Six pieces on {2,4,5,10,16,22} stay fixed from 0→20 through 19→20. The 20-turn lull ends when P1 adds to 19, trading for the piece on 20. RECOVER and 0→6 follow. The position eventually produces a Hold win at 78. A long quiet run can be temporary.
- **II-C · permute · 50335, turns 75–78.** MOVE 18→22, SWAP 23→22, then P1’s sole action, ADD to 19, removes the pieces on 19 and 22. P2 takes the last shared tile via RECOVER. P1’s four pieces lack support, all four reserves fail legal placement on 18 or 19, and no other action remains. This is a lockout despite material in hand.

## How often these situations occurred

Figures below combine screening and confirmation only for the two finalists. The first table counts games with at least one occurrence. Events can overlap.

| Out of 200 each | Two legal families on a triple | Redirect after break | Exactly one saving reply | Multiple masks to break | Break and counterclaim | Stranded turn | Quiet ≥12 | ≥4 removal turns in 12 | Repeated playable start |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| I-C | 34 | 43 | 114 | 25 | 1 | 57 | 11 | 32 | 0 |
| II-C | 33 | 47 | 102 | 18 | 5 | 59 | 30 | 36 | 1 |

- I-C had 41 verified positions out of 1,015 with shared three-site geometry. II-C had 40 out of 1,704. The extra overlap in Developed rarely translated into two immediate legal choices. Family distribution across completed games is stronger evidence for variety.
- Among 305 I-C breaks, 61 were followed by a qualifying switch and 42 of those had a surviving reply outcome. For II-C, 69 of 271 led to switches and 54 of those survived. Different broken episodes can lead to the same later claim. These are episode links, not distinct wins.
- In I-C, 175 of 485 answered episodes had only one defense and 33 involved multiple masks. In II-C the figures were 173 of 447 and 21. Immediate counterclaims occurred only twice and five times respectively. Forced saves were common. Instant reversals were rare.
- The longest fresh quiet intervals in both books occurred with empty benches and FIFO. **I-C · permute · 60308** ran 89 actions from MOVE 17→18 on 111 to 13→14 on 199. A late 9→8 caused two casualties on turn 200. **II-C · standard · 60332** ran 59 actions from SWAP 11→13 on 142 to MOVE 0→3 at the cap. All 90 and 60 respective board layouts, including the starting positions, were distinct. Repetition alone misses these stalls. See [confirmation archive](confirm.tar.gz) using the same path convention with `confirm/`.
