# Which patterns restrict the opponent’s choices?

For each decision without a pending Hold, try every legal action. Credit a family if an action starts no Hold, leaves the game live and gives the opponent a forced Hold win that depends on the family. Exclude any position after that action with another immediate win independent of that family. Test every legal defense against the original claims. A fork can depend on multiple families.

Safe means avoiding immediate defeat and a forced win by the next Hold, within this search only. A safe choice can start its own Hold. Counts describe tactical options, without inferring bot intent. The CSV lists each exposure and an example winning response.

| Suite | Lockouts before any Hold | Decisions without a Hold | Required family | Games | Decisions exposed | Exposing actions | Safe choice exists | Exactly one safe choice | Chose safe | Played exposure |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| trio | 19 | 6065 | bow | 24 | 52 | 345 | 44 | 6 | 44 | 7 |
| trio | 19 | 6065 | bulb | 36 | 72 | 337 | 52 | 8 | 52 | 17 |
| trio | 19 | 6065 | crown | 40 | 113 | 409 | 99 | 6 | 99 | 14 |
| seedtrio | 19 | 6189 | bulb | 29 | 59 | 229 | 43 | 7 | 43 | 15 |
| seedtrio | 19 | 6189 | crown | 42 | 122 | 605 | 103 | 6 | 103 | 16 |
| seedtrio | 19 | 6189 | seed | 30 | 63 | 289 | 51 | 6 | 51 | 11 |
| scythe5 | 14 | 5489 | bulb | 20 | 50 | 252 | 39 | 2 | 39 | 11 |
| scythe5 | 14 | 5489 | crown | 27 | 85 | 325 | 76 | 2 | 76 | 8 |
| scythe5 | 14 | 5489 | scythe | 56 | 176 | 936 | 142 | 15 | 142 | 34 |
