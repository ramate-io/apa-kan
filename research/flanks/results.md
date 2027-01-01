# Matched results

80 scored and replayed games, 40 per book. Intervals resample the 20 independent deck pairs 10,000 times, keeping both seats and books together. Differences are Flanks book minus Book A. Percent differences are in percentage points.

| Metric | Book A | Flanks book | Difference and 95% interval |
|---|---:|---:|---:|
| Actions per game | 50.98 | 49.23 | -1.75 [-9.95, +7.03] |
| Mean occupied sites before play | 9.49 | 9.31 | -0.18 [-0.65, +0.34] |
| Opponent tiles captured per 100 actions | 7.45 | 8.28 | +0.82 [-0.61, +2.08] |
| Tiles gained by flip per 100 actions | 1.91 | 1.57 | -0.34 [-1.07, +0.33] |
| Holds armed per 100 actions | 2.84 | 2.59 | -0.25 [-1.31, +0.78] |
| Multiple masks armed per 100 actions | 0.00 | 0.05 | +0.05 [+0.00, +0.16] |
| Short Arc or Flanks finish offers per 100 actions | 1.52 | 0.10 | -1.42 [-2.25, -0.73] |
| Short Arc or Flanks Holds per 100 actions | 0.74 | 0.05 | -0.68 [-1.38, -0.12] |
| Short Arc or Flanks win (%) | 15.00 | 2.50 | -12.50 [-25.00, +0.00] |
| Short Arc or Flanks sole family win (%) | 15.00 | 2.50 | -12.50 [-25.00, +0.00] |
| Crown win (%) | 5.00 | 10.00 | +5.00 [-7.50, +17.50] |
| Diamond win (%) | 10.00 | 10.00 | +0.00 [-12.50, +12.50] |
| Seed win (%) | 52.50 | 65.00 | +12.50 [-10.00, +35.00] |
| Lockout (%) | 17.50 | 15.00 | -2.50 [-15.00, +10.00] |
| First seat win (%) | 50.00 | 47.50 | -2.50 [-20.00, +15.00] |

## Book A

2039 decisions, 152 opponent tiles captured and 39 gained by flip. 33 Hold wins, 7 lockouts and 0 draws. The Hold counts exclude terminal moves without a reply (1 with a pending mask).

| Family | One away | Finish offered | Holds armed | Unbreakable offered → taken | Games with offer | Games armed | Games won | Sole family |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| Short Arc | 210 | 31 | 15 | 10 → 6 | 17 | 9 | 6 | 6 |
| Crown | 135 | 11 | 4 | 2 → 2 | 4 | 2 | 2 | 2 |
| Diamond | 153 | 18 | 7 | 7 → 4 | 11 | 4 | 4 | 4 |
| Seed | 263 | 56 | 32 | 21 → 21 | 30 | 24 | 21 | 21 |

Across all families the bot chose an unbreakable placement on 33 of 33 decisions with one available. Several winning choices can coexist.

On 54 of 210 decisions one site short of the tested family, opponents occupied every candidate gap. Of 15 Holds armed in that family, 0 included a flip gain and 0 started without any one-away placement in the family.

## Flanks book

1969 decisions, 163 opponent tiles captured and 31 gained by flip. 34 Hold wins, 6 lockouts and 0 draws. The Hold counts exclude terminal moves without a reply (0 with a pending mask).

| Family | One away | Finish offered | Holds armed | Unbreakable offered → taken | Games with offer | Games armed | Games won | Sole family |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| Flanks | 13 | 2 | 1 | 1 → 1 | 2 | 1 | 1 | 1 |
| Crown | 127 | 22 | 8 | 4 → 4 | 8 | 6 | 4 | 4 |
| Diamond | 176 | 18 | 9 | 5 → 4 | 11 | 8 | 4 | 3 |
| Seed | 316 | 71 | 34 | 25 → 25 | 30 | 27 | 26 | 25 |

Across all families the bot chose an unbreakable placement on 34 of 34 decisions with one available. Several winning choices can coexist.

On 1 of 13 decisions one site short of the tested family, opponents occupied every candidate gap. Of 1 Holds armed in that family, 1 included a flip gain and 1 started without any one-away placement in the family.

One away counts geometry before play. A legal finish can also arise by flipping a tile during a move. Unbreakable means no legal reply removes that particular claim. Family counts can overlap. Sole family means every surviving claim belongs to that family. Intervals describe sampling variation for these bots and starters. They are exploratory, with no adjustment for multiple comparisons.
