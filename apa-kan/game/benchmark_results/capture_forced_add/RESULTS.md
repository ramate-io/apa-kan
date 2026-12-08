# Capture forced-ADD vs capture-e

Light package: 150 games per cell, minimax vs minimax, seed 300, release,
`--no-default-features`, `--pick search --search-profile exactplay`
(`eval_capture_score=250`), `--budget nodes:33000,iters:650 --no-depth-probe
--jobs 4`, `--pairings minimax:minimax,minimax:minimax --games 75`,
`--zag-mismatch sum`. Color-permuted twins use `--mirror-palette permute`.
Bots are unchanged: they see the restricted `legal_actions` set and the
existing leaf. No playstyle hints.

Cells:

| cell | ruleset | palette |
|---|---|---|
| `h2h_capture_mm` | `--ruleset capture` (capture-e) | normal |
| `h2h_capture_perm_mm` | `--ruleset capture` | permute |
| `h2h_forced_add_mm` | `--ruleset capture-forced-add` | normal |
| `h2h_forced_add_perm_mm` | `--ruleset capture-forced-add` | permute |

Replay: `cargo run --release --no-default-features -p apa-kan-core --example forced_add_diag -- <name> <file.jsonl.gz> ...`.
Runner: `apa-kan/game/benchmark_results/capture_forced_add/run_h2h.sh`.
Rule edge cases: `RULES.md`.

Elapsed wall (busy-box, `--jobs 4`): capture 3628.9s, capture-perm 1605.8s,
forced-add 2548.0s, forced-add-perm 1092.0s.

## Headline

Forced-ADD **cuts empty-spawn shuffling and shortens games**, but it does
**not** march tiles onto the center. Under team spawn every ADD already
lands on the side-to-move 4-node diamond, and the bots' main response is
to **sit on that diamond** so the rule unbinds, then MOVE/SWAP. Center
occupancy falls. Contact and self-captures rise; some games become a
zugzwang-like hole on a contested diamond.

On the baseline, a legal ADD existed on **67.7%** of plies and the bot
chose not to take it. Under the force that opportunity collapses to
**24.8%** (the bind rate), because diamonds stay occupied.

## Results

`TL (draws)` is turn-limit games, with draws in parentheses. Some
turn-limit games still name a winner by score at the cap. Quiet stretch
is the longest run of plies with no capture (opp or self) and no CLAIM.
Bind rate is `forced_add_binds()` / plies (flag on and `legal_adds`
non-empty). Would-bind is `legal_adds` nonempty regardless of the flag.
Center-sitting is the share of plies with the center occupied, plus the
share of occupied nodes that sit in the control set (center + inner
ring).

| cell | P1 W-D-L | turns mean/med | ends (score / lockout / elim / TL) | opp-caps/g | self-caps/g | quiet mean/med (≥80) | hash ≥3 | center occ / control share | bind / would-bind |
|---|---|---|---|---|---|---|---|---|---|
| capture-e | 65-16-69 | 135.2 / 134.0 | 63 / 43 / 3 / 41 (16) | 6.41 | 7.83 | 55.2 / 47.0 (26) | 0 | 59.5% / 40.8% | 0% / **67.7%** |
| forced-ADD | 71-8-71 | **98.2 / 78.0** | **86** / 35 / **9** / **20 (8)** | 6.61 | **9.86** | **40.5 / 28.0 (22)** | 0 | **41.2% / 36.0%** | **24.8% / 24.8%** |
| capture-e perm | 95-2-53 | 79.0 / 66.0 | 114 / 31 / 0 / 5 (2) | 7.47 | 9.43 | 27.2 / 19.5 (7) | 0 | 31.9% / 33.2% | 0% / 79.8% |
| forced-ADD perm | 70-1-79 | **56.3 / 49.0** | 111 / 37 / 1 / **1 (1)** | 6.97 | 10.00 | **18.4 / 10.0 (4)** | 0 | **20.8% / 30.4%** | **38.9% / 38.9%** |

Action mix and occupancy (replay):

| cell | ADD/g | MOVE/g | SWAP/g | RECOVER/g | CLAIM/g | ADD dest spawn/inner/outer | STM diamond empty 0 / 4 | consecutive bind run mean/med | avg tiles | mean bench |
|---|---|---|---|---|---|---|---|---|---|---|
| capture-e | 23.30 | 78.55 | 27.31 | 6.44 | 0.08 | 44.4 / 30.6 / 25.0 | 6.2% / 11.5% | — | 9.54 | 4.24 |
| forced-ADD | 24.55 | **46.81** | **21.03** | 6.41 | 0.04 | 46.4 / 29.8 / 23.8 | **33.3% / 4.7%** | 5.7 / 5.0 | 9.92 | 3.71 |
| capture-e perm | 21.86 | 41.28 | 9.32 | 7.25 | 0.05 | 42.0 / 31.9 / 26.1 | 2.1% / 12.3% | — | 6.42 | 5.51 |
| forced-ADD perm | 22.22 | **22.81** | **5.91** | 6.09 | 0.05 | 42.5 / 35.2 / 22.3 | **17.5% / 5.5%** | 5.6 / 5.0 | 6.85 | 4.94 |

Lockouts get earlier, not more numerous: capture-e 43 (median 116 turns,
1 under 40) vs forced-ADD 35 (median 74, 4 under 40). Perm lockouts 31
(median 64) vs 37 (median 40, 17 under 40). Visible-hash repeats ≥3:
none in any cell. Occupancy-hash ≥3 stays rare (2 / 11 / 5 / 7 games).

Same-seed pairing (normal decks, 150 shared seeds): forced-ADD is
shorter in 104 games, longer in 33, tied in 13. Of 127 games that are
decisive under both rules, the winner **flips in 62**.

After ply 30 the midgame is still mostly MOVE/SWAP: capture-e 61.7%
MOVE / 24.0% SWAP / 9.8% ADD; forced-ADD 53.8% / 26.8% / 13.2%. The
force is an opening-and-hole tax, not a lasting ADD-only game.

On bind-opportunity ADDs (voluntary on the baseline, mandatory under
the force):

| cell | clean | opp-cap | self-cap |
|---|---|---|---|
| capture-e | 88.7% | 8.8% | 2.5% |
| forced-ADD | 87.2% | 9.3% | 3.4% |
| capture-e perm | 93.0% | 4.5% | 2.4% |
| forced-ADD perm | 90.3% | 5.4% | 4.3% |

## Qualitative log read

Every ADD in these logs lands on a team-diamond node (P1 `{17,18,19,20}`,
P2 `{5,6,7,8}`). That is the legal dest set under team spawn, not a
bot preference. The inner tips (18 and 6) are the most used dests
under both rulesets; the outer tips are the least. Forced-ADD does not
shift dests toward the center.

**Fortress shuffling, not a fortress of pieces, is what the baseline
farms.** Seed 10310 under capture-e is a 200-ply draw: 127 MOVE, 38
SWAP, 28 ADD, midgame (plies 20–80) is 49 MOVE / 8 SWAP / 1 ADD. The
same seed under forced-ADD ends in 26 plies, P2 lockout. After the
opening ADDs the force keeps punching holes: `As3c1@5`, `As2c1@5` —
P2 must ADD onto node 5 and drops three of its own tiles plus one
enemy. Seed 10325 is the same story (200-ply MOVE farm vs 34-ply
lockout with repeated `As2c1@5` / `As1@7`).

**Sitting on the diamond is the dodge.** STM diamond fully occupied
jumps from 6.2% of plies to 33.3%. That is the designed unbind
("every dest occupied"), and the bots use it. Once the four nodes
are full they return to MOVE/SWAP; seed 302 is the long-game version
(forced-ADD 168 plies, 79 MOVE + 35 SWAP, 16 ADD self-captures). So
the rule can clog as well as collapse.

**Counterplay is real.** Occupying your diamond turns the force off.
A capture that clears a diamond node turns it back on for that side.
CLAIM is not an exception while another dest is free, so you cannot
pause to tidy an overwhelmed piece if a hole remains. Opponent tiles
standing on your diamond also fill dests and can unbind you — or
force a contact ADD when a hole opens.

**Zugzwang-like pressure exists, and is concentrated.** Aggregate
bound ADD self-caps only rise 2.5% → 3.4% (perm 2.4% → 4.3%), but
the samples show stacked suicides when the only free dest is a
melee diamond node. Self-captures per game rise 7.83 → 9.86. A few
games detonate in the opening (seed 309: forced-ADD lockout in 13
plies). The suicide-ban still unbinds when *every* ADD would be a
banned suicide, so the worst "must throw a tile away with no enemy
contact" line is not in the legal set.

**Forward play verdict.** Forced-ADD is a decent anti-stall lever
(fewer turn-limits, shorter quiet stretches, fewer MOVEs, more score
wins, even seats 71-8-71) and a weak "push to the center" lever
(center occupancy and control-set share both drop; ADD dests stay on
the diamond; a third of plies are spent with a full diamond so the
rule does not bind). If the goal is "stop empty-spawn MOVE/SWAP
farms," this works. If the goal is "tiles leave the spawn diamond
and fight in the inner ring," sitting on the diamond is too cheap a
dodge — a follow-up would need to tax that sit (for example not
counting an enemy occupant as filling your dest, or forcing a MOVE
off the diamond once it is full).

## Rule-design decisions (as run)

Documented in `RULES.md`. The ones that showed up in the logs:

1. **Bind iff `legal_adds` is nonempty.** Suicide-ban, empty bench,
   and occupied dests already unbind. On forced-ADD, bind% equals
   would-bind% (24.8% / 38.9%). The baseline's 67.7% would-bind is
   the "chose MOVE/SWAP instead" mass this rule targets.
2. **Free spawn = empty node in `add_spawns`** (the team diamond).
   Occupied nodes, own or enemy, even overwhelmed, are not free.
   That is why sitting (and enemy squatters) dodge the force.
3. **Suicide-ban unbinds** rather than forcing a throwaway ADD.
   Pure self-cap bound ADDs are still legal when the same ADD also
   removes an enemy tile (`strict_suicide_add`).
4. **CLAIM is not an exception** while another dest is free.
5. **No bot hints.** Search only sees the smaller action set;
   exactplay still uses `eval_capture_score=250`. Completed ID
   depth rises (4.56 → 5.94 normal, 5.16 → 7.23 perm) because
   branching drops when the force binds.

Play: `cargo run -p apa-kan -- --ruleset capture-forced-add`.
