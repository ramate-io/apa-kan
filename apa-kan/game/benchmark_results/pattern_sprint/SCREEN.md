# Screen decision · 24 December 2026

**Advance I-C and II-C.** Provisional preference for II-C on breadth, with I-C the faster alternative. This decision precedes all confirmation games. Each cell has 40 seeds × two palettes, 50300–50339 inclusive. All 480 games passed replay. No exclusions, substitutions, strength changes or timeouts. Neither pilot data nor historical games enter the comparison.

Both C games reached 74/80 Hold endings with 5/80 lockouts, 69 sole-family wins, five multi-family wins and zero games over by turn 12. Both gave more than two answered claims per game. Both exceeded the preferred break range slightly. The key tradeoff is time versus variety.

- I-C had a 52-turn median and peak occupancy of 13. Crescent accounted for 44/69 sole wins. Only three families cleared the prespecified cutoff. P1 won 23/40 standard and 18/39 decisive permuted games.
- II-C reached a 14-tile median peak and five represented families, led by Long Crescent at 31/69. Its median of 65.5 turns and p90 of 107 raise a pacing concern. P1 won 24/40 standard but 17/40 permuted. Test whether this persists. Do not treat palette permutation as a seat swap.
- I-A and II-A had 49 and 54 lockouts, respectively, and medians of 89.5 and 98.5. I-A’s even seats cannot compensate for 22 pattern endings. II-A managed 19. I-B and II-B improved to 34 and 29, but lockouts still outnumbered Holds. I-B concentrated wins in Crescent. II-B spread its wins more broadly but also had 47/78 decisive P1 wins.
- A → B changes aggregation under the same support test. B → C removes two failure costs, helping movement as well as survival. Average legal MOVE choices per free turn rose from 11.97 to 14.05 in Classic and 11.71 to 13.63 in Developed. The share of active pieces lacking support fell from 34.8% to 20.0% and 34.3% to 17.4%. The comparison cannot separate mobility from reduced pressure.
- In the next 120 games per finalist, look for persistent palette differences, excessive tail length, concentrated family wins, forced replies and failure to finish by pattern. Favor meaningful alternate plans and viable defense over a small seat-balance difference. A marked deterioration in II-C tempo or breadth could favor I-C.

[Raw screen](screen.tar.gz) · [Checksums](SHA256SUMS) · [Method and definitions](README.md) · [Smoke](SMOKE.md) · [Build and scope](ENGINE.md)

## Complete screen

Counts are from P1’s perspective. Peak/out gives the median maxima on the entire board and outside each piece owner’s own home. Top share uses sole-family wins only. A represented family has at least two such wins and at least 5% of the cell or palette’s sole-family wins. Intervals are descriptive because seeds are shared.

| Game | Palette | n | W-D-L | P1 (95% Wilson) | Hold | Lock | Material | Rep | Cap | Turns med/p90 | ≤12 | Peak/out | Broken/answered | No reply | MOVE | Top share | Families |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| I-A | both | 80 | 38-5-37 | 50.7% (39.6%–61.7%) | 22 | 49 | 4 | 0 | 5 | 89.5/146 | 0 | 11.0/8.0 | 38/60 | 0 | 95.8% | 68.2% | 3 |
| I-A | permute | 40 | 18-2-20 | 47.4% (32.5%–62.7%) | 9 | 25 | 4 | 0 | 2 | 93.5/132 | 0 | 11.0/8.0 | 20/29 | 0 | 95.6% | 66.7% | 2 |
| I-A | standard | 40 | 20-3-17 | 54.1% (38.4%–69.0%) | 13 | 24 | 0 | 0 | 3 | 83.0/147 | 0 | 10.5/7.5 | 18/31 | 0 | 96.0% | 69.2% | 2 |
| I-B | both | 80 | 37-5-38 | 49.3% (38.3%–60.4%) | 34 | 41 | 0 | 1 | 4 | 67.0/125 | 0 | 11.0/8.0 | 59/93 | 1 | 96.2% | 70.6% | 5 |
| I-B | permute | 40 | 22-2-16 | 57.9% (42.2%–72.2%) | 17 | 21 | 0 | 0 | 2 | 60.0/113 | 0 | 11.0/8.0 | 28/45 | 0 | 95.4% | 70.6% | 2 |
| I-B | standard | 40 | 15-3-22 | 40.5% (26.4%–56.5%) | 17 | 20 | 0 | 1 | 2 | 77.0/130 | 0 | 12.0/9.0 | 31/48 | 1 | 96.9% | 70.6% | 2 |
| I-C | both | 80 | 41-1-38 | 51.9% (41.0%–62.6%) | 74 | 5 | 0 | 0 | 1 | 52.0/90 | 0 | 13.0/10.0 | 131/205 | 0 | 99.1% | 63.8% | 3 |
| I-C | permute | 40 | 18-1-21 | 46.2% (31.6%–61.4%) | 36 | 3 | 0 | 0 | 1 | 49.0/90 | 0 | 13.0/10.0 | 61/97 | 0 | 99.3% | 69.7% | 3 |
| I-C | standard | 40 | 23-0-17 | 57.5% (42.2%–71.5%) | 38 | 2 | 0 | 0 | 0 | 55.0/84 | 0 | 13.0/9.0 | 70/108 | 0 | 98.9% | 58.3% | 3 |
| II-A | both | 80 | 45-2-33 | 57.7% (46.6%–68.0%) | 19 | 54 | 5 | 0 | 2 | 98.5/159 | 0 | 11.0/8.0 | 17/36 | 0 | 95.0% | 42.1% | 3 |
| II-A | permute | 40 | 23-1-16 | 59.0% (43.4%–72.9%) | 12 | 24 | 3 | 0 | 1 | 95.0/159 | 0 | 11.0/8.0 | 8/20 | 0 | 94.8% | 58.3% | 2 |
| II-A | standard | 40 | 22-1-17 | 56.4% (41.0%–70.7%) | 7 | 30 | 2 | 0 | 1 | 103.5/159 | 0 | 11.0/8.0 | 9/16 | 0 | 95.2% | 57.1% | 2 |
| II-B | both | 80 | 47-2-31 | 60.3% (49.2%–70.4%) | 29 | 49 | 0 | 2 | 0 | 68.0/122 | 0 | 12.0/8.0 | 26/55 | 0 | 96.0% | 39.3% | 5 |
| II-B | permute | 40 | 25-2-13 | 65.8% (49.9%–78.8%) | 15 | 23 | 0 | 2 | 0 | 73.0/120 | 0 | 12.0/8.0 | 12/27 | 0 | 95.5% | 53.3% | 3 |
| II-B | standard | 40 | 22-0-18 | 55.0% (39.8%–69.3%) | 14 | 26 | 0 | 0 | 0 | 65.0/143 | 0 | 12.0/8.0 | 14/28 | 0 | 96.5% | 53.8% | 3 |
| II-C | both | 80 | 41-0-39 | 51.2% (40.5%–61.9%) | 74 | 5 | 1 | 0 | 0 | 65.5/107 | 0 | 14.0/10.0 | 117/191 | 1 | 99.4% | 44.9% | 5 |
| II-C | permute | 40 | 17-0-23 | 42.5% (28.5%–57.8%) | 35 | 4 | 1 | 0 | 0 | 63.0/92 | 0 | 13.5/10.0 | 54/89 | 1 | 99.2% | 44.1% | 4 |
| II-C | standard | 40 | 24-0-16 | 60.0% (44.6%–73.7%) | 39 | 1 | 0 | 0 | 0 | 73.0/110 | 0 | 15.0/10.0 | 63/102 | 0 | 99.6% | 45.7% | 5 |

Decision recorded at 2026-12-24 19:13:04 UTC. Screening ran from 18:13:11 to 19:12:29 UTC. Worker counts increased from two to three to four as builds finished. The prefixes of one and six seeds were revalidated when extending the run. Count each game once.
