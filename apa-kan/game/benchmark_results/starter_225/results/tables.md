# Matched estimates for #225 and #226

C is the 27.natural control in the factorial. All size.profile games use C rules. Remove keeps removals only, Flip keeps flips only, Neither disables both. The controls occur once.

Rates count events per 100 played decisions. Offers count starts with ≥1 qualifying legal action. Take is the percentage of those starts where the player selected one. Brackets give 95% intervals from deleting whole seed pairs. A dash marks an undefined estimate. Sparse groups are inconclusive. See METHODS.md and estimates.csv for definitions and denominators.

## Primary paired differences

| Disabled | Event | Offer Δ | Rate Δ | Take Δ (pp) |
|---|---|---|---|---|
| flips | capture | -1.90 [-5.89, 2.08] | 0.07 [-0.66, 0.80] | 1.45 [-0.56, 3.46] |
| removals | gain | 10.93 [8.97, 12.88] | 6.35 [4.94, 7.76] | 0.41 [-7.18, 8.00] |

The interaction is Neither − Remove − Flip + C. It includes subsequent changes in play, deployment and FIFO access. The two primary changes are rate differences.

## Factorial

| Cell | Actions | Mean board | Hold % | Cap % | Capture rate | Gain rate |
|---|---|---|---|---|---|---|
| 27.natural | 66.03 | 10.53 | 93.75 | 0.00 | 6.72 | 2.97 |
| Remove | 91.61 | 10.58 | 85.00 | 7.50 | 6.79 | 0.00 |
| Flip | 47.06 | 11.56 | 100.00 | 0.00 | 0.00 | 9.32 |
| Neither | 73.06 | 14.14 | 95.00 | 3.75 | 0.00 | 0.00 |
| interaction | 0.41 [-13.74, 14.57] | 2.53 [1.63, 3.42] | 3.75 [-6.09, 13.59] | -3.75 [-10.41, 2.91] | -0.07 [-0.80, 0.66] | -6.35 [-7.76, -4.94] |

## Game outcomes

| Group | Games | P1 W/D/L | Hold / lock / cap / rep / elim | Length median / p90 | Peak mean | First Hold n / mean turn | Breakable / replies |
|---|---|---|---|---|---|---|---|
| 27.natural | 80 | 31 / 0 / 49 | 75 / 5 / 0 / 0 / 0 | 63 / 95 | 13.95 | 78 / 55.33 | 88 / 163 |
| 27.nobead | 80 | 41 / 1 / 38 | 78 / 1 / 1 / 0 / 0 | 54.5 / 86 | 14.81 | 79 / 48.01 | 122 / 200 |
| 27.nobraid | 80 | 45 / 3 / 32 | 66 / 10 / 3 / 0 / 1 | 79 / 144 | 13.62 | 73 / 59.56 | 226 / 292 |
| 27.neither | 80 | 46 / 0 / 34 | 76 / 4 / 0 / 0 / 0 | 60 / 104 | 14.76 | 79 / 47.51 | 218 / 294 |
| 27.nozag | 80 | 40 / 0 / 40 | 79 / 1 / 0 / 0 / 0 | 52 / 85 | 15.47 | 79 / 44.84 | 158 / 237 |
| 27.asymmetric | 80 | 37 / 1 / 42 | 78 / 1 / 0 / 1 / 0 | 57 / 90 | 14.15 | 80 / 49.77 | 145 / 223 |
| 54.natural | 80 | 43 / 0 / 37 | 66 / 14 / 0 / 0 / 0 | 55.5 / 115 | 13.49 | 70 / 53.04 | 94 / 160 |
| 54.nobead | 80 | 39 / 0 / 41 | 79 / 1 / 0 / 0 / 0 | 54 / 88 | 14.82 | 80 / 42.84 | 135 / 214 |
| 54.nobraid | 80 | 40 / 1 / 39 | 66 / 13 / 1 / 0 / 0 | 63.5 / 119 | 13.68 | 75 / 46.72 | 163 / 229 |
| 54.neither | 80 | 44 / 0 / 36 | 80 / 0 / 0 / 0 / 0 | 59 / 104 | 14.59 | 80 / 46.31 | 228 / 308 |
| 54.nozag | 80 | 45 / 0 / 35 | 79 / 1 / 0 / 0 / 0 | 48.5 / 76 | 14.66 | 80 / 40.61 | 150 / 229 |
| 54.asymmetric | 80 | 39 / 2 / 39 | 75 / 3 / 2 / 0 / 0 | 54 / 80 | 13.65 | 79 / 44.00 | 117 / 192 |
| Remove | 80 | 33 / 6 / 41 | 68 / 6 / 6 / 0 / 0 | 77.5 / 158 | 14.04 | 75 / 59.59 | 219 / 287 |
| Flip | 80 | 37 / 0 / 43 | 80 / 0 / 0 / 0 / 0 | 45.5 / 63 | 15.88 | 80 / 38.77 | 124 / 204 |
| Neither | 80 | 41 / 3 / 36 | 76 / 1 / 3 / 0 / 0 | 61 / 129 | 17.45 | 79 / 32.14 | 528 / 604 |

## Tactical choices

| Group | Decisions | Capture offer / rate / take | Clean capture rate | Mutual rate | No-capture games | Gain offer / rate / take |
|---|---|---|---|---|---|---|
| 27.natural | 5282 | 33.43 / 6.72 / 20.10 | 2.69 | 4.03 | 6 | 5.17 / 2.97 / 57.51 |
| 27.nobead | 4975 | 21.07 / 4.02 / 19.08 | 1.77 | 2.19 | 11 | 9.79 / 5.35 / 54.62 |
| 27.nobraid | 7157 | 30.60 / 7.38 / 24.11 | 2.88 | 4.50 | 2 | 6.55 / 3.95 / 60.34 |
| 27.neither | 5368 | 21.44 / 4.51 / 21.03 | 2.29 | 2.18 | 10 | 14.98 / 9.00 / 60.07 |
| 27.nozag | 4581 | 14.65 / 3.10 / 21.16 | 1.33 | 1.68 | 19 | 16.72 / 10.04 / 60.05 |
| 27.asymmetric | 4975 | 28.58 / 5.45 / 19.06 | 2.31 | 3.12 | 3 | 10.07 / 6.15 / 61.08 |
| 54.natural | 5291 | 32.32 / 7.18 / 22.22 | 3.14 | 4.03 | 5 | 6.29 / 3.82 / 60.66 |
| 54.nobead | 4664 | 15.74 / 3.82 / 24.25 | 1.76 | 1.99 | 20 | 12.56 / 6.58 / 52.39 |
| 54.nobraid | 5668 | 31.18 / 6.76 / 21.68 | 2.52 | 4.18 | 4 | 7.29 / 4.32 / 59.32 |
| 54.neither | 5364 | 21.09 / 4.25 / 20.16 | 1.98 | 2.24 | 14 | 19.33 / 13.72 / 70.97 |
| 54.nozag | 4194 | 13.52 / 3.10 / 22.93 | 0.93 | 2.12 | 28 | 16.17 / 9.56 / 59.14 |
| 54.asymmetric | 4752 | 23.86 / 5.43 / 22.75 | 2.71 | 2.67 | 14 | 8.69 / 4.90 / 56.42 |
| Remove | 7329 | 31.53 / 6.79 / 21.55 | 2.76 | 4.04 | 7 | 0.00 / 0.00 / — |
| Flip | 3765 | 0.00 / 0.00 / — | 0.00 | 0.00 | 80 | 16.10 / 9.32 / 57.92 |
| Neither | 5845 | 0.00 / 0.00 / — | 0.00 | 0.00 | 80 | 0.00 / 0.00 / — |

## Paired changes under C

| Contrast | Capture offer Δ | Capture rate Δ | Gain rate Δ | SWAP rate Δ |
|---|---|---|---|---|
| 27.nobead - 27.natural | -12.37 [-16.66, -8.08] | -2.70 [-3.54, -1.86] | 2.37 [1.17, 3.58] | 5.14 [2.92, 7.37] |
| 27.nobraid - 27.natural | -2.83 [-6.70, 1.03] | 0.66 [-0.12, 1.43] | 0.98 [0.01, 1.95] | 7.39 [4.24, 10.54] |
| 27.neither - 27.natural | -11.99 [-16.38, -7.61] | -2.21 [-3.30, -1.12] | 6.03 [4.43, 7.62] | 13.17 [9.33, 17.01] |
| 27.nozag - 27.natural | -18.79 [-22.87, -14.71] | -3.62 [-4.46, -2.78] | 7.07 [5.08, 9.06] | 8.91 [5.67, 12.14] |
| 27.asymmetric - 27.natural | -4.85 [-9.64, -0.06] | -1.27 [-2.20, -0.34] | 3.18 [1.16, 5.19] | 6.29 [3.14, 9.44] |
| 54.natural - 27.natural | -1.12 [-7.47, 5.24] | 0.46 [-0.78, 1.70] | 0.85 [-0.55, 2.24] | 0.37 [-2.71, 3.45] |
| 54.nobead - 54.natural | -16.58 [-20.55, -12.61] | -3.37 [-4.14, -2.59] | 2.76 [1.26, 4.27] | 7.35 [4.19, 10.52] |
| 54.nobead - 27.nobead | -5.33 [-8.91, -1.75] | -0.20 [-1.14, 0.74] | 1.24 [-0.55, 3.02] | 2.58 [-0.53, 5.69] |
| 54.nobraid - 54.natural | -1.14 [-5.87, 3.59] | -0.42 [-1.33, 0.48] | 0.50 [-0.91, 1.92] | 5.06 [2.52, 7.60] |
| 54.nobraid - 27.nobraid | 0.58 [-4.36, 5.51] | -0.62 [-1.56, 0.32] | 0.37 [-1.03, 1.77] | -1.95 [-4.70, 0.79] |
| 54.neither - 54.natural | -11.23 [-16.59, -5.88] | -2.93 [-3.99, -1.87] | 9.90 [4.69, 15.11] | 14.52 [8.85, 20.18] |
| 54.neither - 27.neither | -0.36 [-4.63, 3.92] | -0.26 [-1.20, 0.68] | 4.72 [-0.50, 9.95] | 1.72 [-3.42, 6.86] |
| 54.nozag - 54.natural | -18.80 [-23.29, -14.30] | -4.08 [-5.18, -2.98] | 5.74 [2.88, 8.60] | 8.17 [5.37, 10.96] |
| 54.nozag - 27.nozag | -1.13 [-5.30, 3.04] | -0.00 [-0.95, 0.95] | -0.48 [-4.07, 3.11] | -0.37 [-4.52, 3.78] |
| 54.asymmetric - 54.natural | -8.46 [-12.60, -4.31] | -1.75 [-2.78, -0.73] | 1.09 [-0.41, 2.58] | 3.67 [0.64, 6.70] |
| 54.asymmetric - 27.asymmetric | -4.72 [-10.32, 0.88] | -0.02 [-1.39, 1.35] | -1.25 [-3.67, 1.18] | -2.25 [-5.83, 1.33] |

## Means per side

| Group | Bead / braid / zag in pool | In eleven | Deployed | Normal singles fixed / actual | Replaced | Cost |
|---|---|---|---|---|---|---|
| 27.natural | 3.05 / 10.54 / 8.47 | 1.80 / 3.69 / 3.73 | 1.49 / 3.18 / 3.14 | 2.42 / 2.42 | 0.00 | 16.61 |
| 27.nobead | 0.00 / 10.54 / 8.47 | 0.00 / 4.01 / 3.88 | 0.00 / 3.16 / 2.98 | 3.44 / 2.92 | 1.26 | 16.64 |
| 27.nobraid | 3.05 / 0.00 / 8.47 | 1.77 / 0.00 / 3.85 | 1.58 / 0.00 / 3.41 | 4.76 / 4.38 | 2.10 | 16.65 |
| 27.neither | 0.00 / 0.00 / 8.47 | 0.00 / 0.00 / 4.00 | 0.00 / 0.00 / 2.76 | 5.78 / 5.25 | 2.54 | 16.65 |
| 27.nozag | 3.05 / 10.54 / 0.00 | 1.68 / 4.00 / 0.00 | 1.24 / 2.61 / 0.00 | 3.56 / 3.11 | 2.45 | 16.56 |
| 27.asymmetric | 1.57 / 5.33 / 8.47 | 0.96 / 2.02 / 3.88 | 0.76 / 1.73 / 2.76 | 4.08 / 3.73 | 1.64 | 16.64 |
| 54.natural | 5.91 / 20.07 / 17.75 | 2.10 / 3.05 / 3.36 | 1.79 / 2.42 / 2.84 | 2.70 / 2.70 | 0.00 | 16.96 |
| 54.nobead | 0.00 / 20.07 / 17.75 | 0.00 / 3.62 / 3.54 | 0.00 / 2.58 / 2.55 | 3.94 / 3.04 | 2.14 | 16.96 |
| 54.nobraid | 5.91 / 0.00 / 17.75 | 2.14 / 0.00 / 3.59 | 1.82 / 0.00 / 2.51 | 4.71 / 3.98 | 3.41 | 16.96 |
| 54.neither | 0.00 / 0.00 / 17.75 | 0.00 / 0.00 / 4.01 | 0.00 / 0.00 / 2.54 | 5.95 / 4.86 | 3.92 | 16.96 |
| 54.nozag | 5.91 / 20.07 / 0.00 | 1.95 / 3.45 / 0.00 | 1.39 / 1.88 / 0.00 | 3.70 / 3.05 | 3.59 | 16.96 |
| 54.asymmetric | 2.94 / 10.09 / 17.75 | 1.19 / 1.62 / 3.84 | 0.89 / 1.23 / 2.64 | 4.26 / 3.54 | 2.55 | 16.96 |

## Asymmetric changes from matched natural seats

| Side | Win Δ (pp) | Capture rate Δ | Opponent capture rate Δ | Gain rate Δ | Opponent gain rate Δ |
|---|---|---|---|---|---|
| 27 changed | 31.25 [16.91, 45.59] | -1.92 [-3.08, -0.75] | -0.63 [-2.11, 0.84] | 4.74 [2.54, 6.95] | 1.62 [-0.54, 3.79] |
| 27 intact | -32.50 [-47.23, -17.77] | -0.63 [-2.11, 0.84] | -1.92 [-3.08, -0.75] | 1.62 [-0.54, 3.79] | 4.74 [2.54, 6.95] |
| 54 changed | 2.50 [-12.84, 17.84] | -2.02 [-3.22, -0.82] | -1.49 [-2.80, -0.18] | 1.26 [-0.50, 3.02] | 0.91 [-0.73, 2.55] |
| 54 intact | -5.00 [-20.28, 10.28] | -1.49 [-2.80, -0.18] | -2.02 [-3.22, -0.82] | 0.91 [-0.73, 2.55] | 1.26 [-0.50, 3.02] |

## When clean captures and flips coexist

| Natural pool | Offers required | Starts | Clean capture / flip / other / neither | Any gain | Hit common ID via capture / gain |
|---|---|---|---|---|---|
| 27.natural | clean_cap_gain | 32 | 4 / 19 / 0 / 9 | 19 | 0 / 1 |
| 27.natural | clean_cap_gain_same | 3 | 0 / 2 / 0 / 1 | 2 | 0 / 1 |
| 27.natural | clean | 32 | 4 / 19 / 0 / 9 | 19 | 0 / 1 |
| 27.natural | clean_same | 3 | 0 / 2 / 0 / 1 | 2 | 0 / 1 |
| 54.natural | clean_cap_gain | 47 | 6 / 28 / 1 / 12 | 29 | 1 / 8 |
| 54.natural | clean_cap_gain_same | 10 | 1 / 7 / 1 / 1 | 8 | 1 / 8 |
| 54.natural | clean | 45 | 6 / 28 / 0 / 11 | 28 | 1 / 7 |
| 54.natural | clean_same | 9 | 1 / 7 / 0 / 1 | 7 | 1 / 7 |

clean_cap_gain accepts any beneficial flip. clean requires a clean flip. The suffix same restricts both offers to a common opposing tile.

## Surrounds prevented by removals

| Natural pool | ADD bans / placements | Starts losing every gain / eligible | Legal actions losing a gain / eligible | Chosen actions losing a gain / eligible | Displaced target / neighbor removed |
|---|---|---|---|---|---|
| 27.natural | 18769 / 47681 | 111 / 384 | 158 / 544 | 19 / 176 | 10 / 6 |
| 54.natural | 16702 / 44992 | 142 / 475 | 174 / 618 | 17 / 219 | 4 / 9 |

Eligibility requires an intact surround of an enemy after legal placement or displacement. The last column counts spoiled hostile SWAP surrounds on chosen actions.

## Winning sites and quiet runs

| Group | Sites after reply | Foreign before / after | Last changed by flip / recovery | Quiet ≥20 | Crowded and quiet ≥20 | Cap without Hold |
|---|---|---|---|---|---|---|
| 27.natural | 334 | 81 / 82 | 65 / 23 | 0 | 0 | 0 |
| 27.nobead | 374 | 113 / 113 | 121 / 6 | 2 | 0 | 0 |
| 27.nobraid | 321 | 109 / 110 | 105 / 20 | 4 | 0 | 1 |
| 27.neither | 384 | 138 / 143 | 175 / 4 | 0 | 0 | 0 |
| 27.nozag | 403 | 137 / 140 | 168 / 3 | 0 | 0 | 0 |
| 27.asymmetric | 373 | 104 / 103 | 114 / 12 | 2 | 0 | 0 |
| 54.natural | 301 | 74 / 74 | 73 / 13 | 3 | 0 | 0 |
| 54.nobead | 377 | 115 / 117 | 133 / 2 | 0 | 0 | 0 |
| 54.nobraid | 314 | 85 / 85 | 91 / 8 | 2 | 0 | 0 |
| 54.neither | 404 | 157 / 156 | 183 / 8 | 1 | 0 | 0 |
| 54.nozag | 387 | 130 / 131 | 140 / 4 | 0 | 0 | 0 |
| 54.asymmetric | 346 | 98 / 98 | 105 / 10 | 3 | 0 | 0 |
| Remove | 292 | 24 / 24 | 0 / 25 | 7 | 0 | 0 |
| Flip | 397 | 122 / 123 | 144 / 0 | 0 | 0 | 0 |
| Neither | 358 | 0 / 0 | 0 / 0 | 5 | 4 | 0 |

Sites count the union of the winning exact masks. Quiet and crowded columns count games. These are exploratory screens for stalled play.

## Lead associations

| Group | Checkpoint | Score | Observed / games | Tied | Leader W/D/L | Decisive leader win % |
|---|---|---|---|---|---|---|
| 27.natural | before_hold | flips | 78 / 80 | 40 | 34 / 0 / 4 | 89.47 [79.68, 99.27] |
| 27.natural | before_hold | material | 78 / 80 | 12 | 53 / 0 / 13 | 80.30 [70.84, 89.77] |
| 27.natural | before_hold | preserved | 78 / 80 | 25 | 39 / 0 / 14 | 73.58 [60.57, 86.60] |
| 27.natural | before_geo | flips | 78 / 80 | 68 | 8 / 0 / 2 | 80.00 [50.88, 109.12] |
| 27.natural | before_geo | material | 78 / 80 | 45 | 25 / 0 / 8 | 75.76 [61.35, 90.16] |
| 27.natural | before_geo | preserved | 78 / 80 | 54 | 16 / 0 / 8 | 66.67 [48.13, 85.21] |
| 27.natural | 10 | flips | 80 / 80 | 80 | 0 / 0 / 0 | — |
| 27.natural | 10 | material | 80 / 80 | 78 | 2 / 0 / 0 | 100.00 [100.00, 100.00] |
| 27.natural | 10 | preserved | 80 / 80 | 80 | 0 / 0 / 0 | — |
| 27.natural | 20 | flips | 79 / 80 | 71 | 5 / 0 / 3 | 62.50 [18.68, 106.32] |
| 27.natural | 20 | material | 79 / 80 | 46 | 24 / 0 / 9 | 72.73 [55.90, 89.55] |
| 27.natural | 20 | preserved | 79 / 80 | 59 | 16 / 0 / 4 | 80.00 [61.44, 98.56] |
| 27.natural | 40 | flips | 72 / 80 | 43 | 23 / 0 / 6 | 79.31 [64.61, 94.01] |
| 27.natural | 40 | material | 72 / 80 | 12 | 43 / 0 / 17 | 71.67 [59.01, 84.33] |
| 27.natural | 40 | preserved | 72 / 80 | 25 | 32 / 0 / 15 | 68.09 [53.17, 83.00] |
| 27.natural | 60 | flips | 44 / 80 | 23 | 17 / 0 / 4 | 80.95 [63.24, 98.67] |
| 27.natural | 60 | material | 44 / 80 | 5 | 31 / 0 / 8 | 79.49 [66.61, 92.36] |
| 27.natural | 60 | preserved | 44 / 80 | 9 | 28 / 0 / 7 | 80.00 [65.02, 94.98] |
| 27.natural | 100 | flips | 4 / 80 | 2 | 2 / 0 / 0 | 100.00 [100.00, 100.00] |
| 27.natural | 100 | material | 4 / 80 | 0 | 2 / 0 / 2 | 50.00 [-16.57, 116.57] |
| 27.natural | 100 | preserved | 4 / 80 | 2 | 1 / 0 / 1 | 50.00 [-91.23, 191.23] |
| Flip | before_hold | flips | 80 / 80 | 28 | 48 / 0 / 4 | 92.31 [84.68, 99.94] |
| Flip | before_hold | material | 80 / 80 | 28 | 48 / 0 / 4 | 92.31 [84.68, 99.94] |
| Flip | before_hold | preserved | 80 / 80 | 80 | 0 / 0 / 0 | — |
| Flip | before_geo | flips | 80 / 80 | 64 | 15 / 0 / 1 | 93.75 [80.72, 106.78] |
| Flip | before_geo | material | 80 / 80 | 64 | 15 / 0 / 1 | 93.75 [80.72, 106.78] |
| Flip | before_geo | preserved | 80 / 80 | 80 | 0 / 0 / 0 | — |
| Flip | 10 | flips | 80 / 80 | 80 | 0 / 0 / 0 | — |
| Flip | 10 | material | 80 / 80 | 80 | 0 / 0 / 0 | — |
| Flip | 10 | preserved | 80 / 80 | 80 | 0 / 0 / 0 | — |
| Flip | 20 | flips | 79 / 80 | 63 | 13 / 0 / 3 | 81.25 [54.13, 108.37] |
| Flip | 20 | material | 79 / 80 | 63 | 13 / 0 / 3 | 81.25 [54.13, 108.37] |
| Flip | 20 | preserved | 79 / 80 | 79 | 0 / 0 / 0 | — |
| Flip | 40 | flips | 56 / 80 | 19 | 34 / 0 / 3 | 91.89 [82.64, 101.14] |
| Flip | 40 | material | 56 / 80 | 19 | 34 / 0 / 3 | 91.89 [82.64, 101.14] |
| Flip | 40 | preserved | 56 / 80 | 56 | 0 / 0 / 0 | — |
| Flip | 60 | flips | 15 / 80 | 1 | 13 / 0 / 1 | 92.86 [77.94, 107.77] |
| Flip | 60 | material | 15 / 80 | 1 | 13 / 0 / 1 | 92.86 [77.94, 107.77] |
| Flip | 60 | preserved | 15 / 80 | 15 | 0 / 0 / 0 | — |
| Flip | 100 | flips | 0 / 80 | 0 | 0 / 0 / 0 | — |
| Flip | 100 | material | 0 / 80 | 0 | 0 / 0 / 0 | — |
| Flip | 100 | preserved | 0 / 80 | 0 | 0 / 0 / 0 | — |
| 54.natural | before_hold | flips | 70 / 80 | 34 | 34 / 0 / 2 | 94.44 [86.61, 102.28] |
| 54.natural | before_hold | material | 70 / 80 | 20 | 43 / 0 / 7 | 86.00 [76.50, 95.50] |
| 54.natural | before_hold | preserved | 70 / 80 | 31 | 30 / 0 / 9 | 76.92 [62.67, 91.17] |
| 54.natural | before_geo | flips | 77 / 80 | 66 | 8 / 0 / 3 | 72.73 [43.23, 102.23] |
| 54.natural | before_geo | material | 77 / 80 | 47 | 21 / 0 / 9 | 70.00 [52.15, 87.85] |
| 54.natural | before_geo | preserved | 77 / 80 | 52 | 16 / 0 / 9 | 64.00 [40.02, 87.98] |
| 54.natural | 10 | flips | 80 / 80 | 80 | 0 / 0 / 0 | — |
| 54.natural | 10 | material | 80 / 80 | 78 | 1 / 0 / 1 | 50.00 [-91.23, 191.23] |
| 54.natural | 10 | preserved | 80 / 80 | 78 | 1 / 0 / 1 | 50.00 [-91.23, 191.23] |
| 54.natural | 20 | flips | 80 / 80 | 74 | 4 / 0 / 2 | 66.67 [20.54, 112.79] |
| 54.natural | 20 | material | 80 / 80 | 40 | 24 / 0 / 16 | 60.00 [44.99, 75.01] |
| 54.natural | 20 | preserved | 80 / 80 | 54 | 14 / 0 / 12 | 53.85 [34.85, 72.84] |
| 54.natural | 40 | flips | 66 / 80 | 42 | 19 / 0 / 5 | 79.17 [61.64, 96.69] |
| 54.natural | 40 | material | 66 / 80 | 10 | 37 / 0 / 19 | 66.07 [51.49, 80.65] |
| 54.natural | 40 | preserved | 66 / 80 | 22 | 26 / 0 / 18 | 59.09 [43.33, 74.85] |
| 54.natural | 60 | flips | 35 / 80 | 11 | 21 / 0 / 3 | 87.50 [73.58, 101.42] |
| 54.natural | 60 | material | 35 / 80 | 5 | 23 / 0 / 7 | 76.67 [60.79, 92.55] |
| 54.natural | 60 | preserved | 35 / 80 | 8 | 16 / 0 / 11 | 59.26 [38.24, 80.28] |
| 54.natural | 100 | flips | 14 / 80 | 6 | 6 / 0 / 2 | 75.00 [40.87, 109.13] |
| 54.natural | 100 | material | 14 / 80 | 3 | 8 / 0 / 3 | 72.73 [42.63, 102.82] |
| 54.natural | 100 | preserved | 14 / 80 | 0 | 9 / 0 / 5 | 64.29 [39.19, 89.38] |

Draws remain unresolved. Fixed checkpoints require the game to reach that action. Pre-threat snapshots require the threat to occur. These are descriptive associations.
