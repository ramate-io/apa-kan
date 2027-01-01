# Which patterns restrict the opponent’s choices?

For each decision without a pending Hold, try every legal action. Credit a family if an action starts no Hold, leaves the game live and gives the opponent a forced Hold win that depends on the family. Exclude any position after that action with another immediate win independent of that family. Test every legal defense against the original claims. A fork can depend on multiple families.

Safe means avoiding immediate defeat and a forced win by the next Hold, within this search only. A safe choice can start its own Hold. Counts describe tactical options, without inferring bot intent. The CSV lists each exposure and an example winning response.

| Suite | Lockouts before any Hold | Decisions without a Hold | Required family | Games | Decisions exposed | Exposing actions | Safe choice exists | Exactly one safe choice | Chose safe | Played exposure |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| trident | 23 | 5945 | bow | 16 | 28 | 103 | 21 | 1 | 21 | 7 |
| trident | 23 | 5945 | bulb | 22 | 49 | 321 | 41 | 5 | 41 | 8 |
| trident | 23 | 5945 | crown | 36 | 101 | 321 | 89 | 3 | 89 | 12 |
| trident | 23 | 5945 | seed | 33 | 62 | 290 | 50 | 5 | 50 | 10 |
| trident | 23 | 5945 | trident | 10 | 22 | 120 | 21 | 3 | 21 | 0 |
| six | 23 | 5627 | bow | 11 | 26 | 67 | 23 | 3 | 23 | 2 |
| six | 23 | 5627 | bulb | 12 | 14 | 38 | 9 | 1 | 9 | 2 |
| six | 23 | 5627 | crown | 31 | 60 | 279 | 51 | 6 | 51 | 6 |
| six | 23 | 5627 | horn | 49 | 127 | 720 | 110 | 15 | 110 | 14 |
| six | 23 | 5627 | seed | 20 | 39 | 137 | 35 | 0 | 35 | 4 |
| six | 23 | 5627 | trident | 8 | 11 | 29 | 10 | 0 | 10 | 0 |
| reduced | 22 | 5549 | bulb | 16 | 24 | 124 | 20 | 1 | 20 | 4 |
| reduced | 22 | 5549 | crown | 31 | 78 | 350 | 66 | 5 | 66 | 11 |
| reduced | 22 | 5549 | horn | 45 | 146 | 778 | 126 | 17 | 126 | 18 |
| reduced | 22 | 5549 | trident | 11 | 20 | 55 | 16 | 2 | 16 | 3 |
