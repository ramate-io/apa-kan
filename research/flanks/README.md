# Five-site Scythe on J7 with 22/22 decks

**Research only. Keep this draft unmerged.** I would keep Crown, Seed and Bulb on #283. Scythe provides a distinct center route, but it won more often than Crown and Bulb combined. This comparison keeps the same-site, one-reply Hold. It does not test pivoting on consecutive turns.

Scythe uses **15, 14, 16, 0, 3** and its reflection **15, 17, 16, 0, 3**, rotated around the eight petals. A player's own home sites never count. Both hands of the shape give each player ten legal Scythes alongside five Crowns and five Bulbs. Each of the Seed and Bow trios has 15 placements in total. The earlier four-site Scythe is a separate experiment.

| Per 80 games | Crown, Seed, Bulb | Crown, Scythe, Bulb |
|---|---:|---:|
| Hold wins / lockouts / elimination wins / turn limit | 57 / 21 / 1 / 1 | 58 / 18 / 0 / 4 |
| Wins involving Crown / candidate / Bulb | 24 / 16 / 21 | 10 / 36 / 12 |
| Wins involving more than one family | 4 | 0 |
| Median / mean actions | 70.5 / 78.50 | 57.5 / 69.75 |
| Captured tiles per game | 6.11 | 5.06 |
| Captured tiles per 100 actions | 7.79 | 7.26 |
| Center occupied before an action | 46.35% | 54.09% |

Scythe featured in 16 of 29 starter Hold wins and 20 of 29 collector Hold wins. Seed featured in 10 of 28 and 6 of 29 respectively. Counting each game once, replacing Seed raised the share of Hold wins involving the candidate by **34.0 percentage points** (paired 95% interval +17.5 to +50.7). Multiple families could win together.

Games averaged 8.75 fewer actions (95% interval −16.72 to −0.38) and 1.05 fewer captures (−1.97 to −0.15). Evidence for a change in captures per 100 actions was weaker (−0.53, −1.36 to +0.28). The lockout difference was −3.75 percentage points (−15.00 to +7.50).

## What changed tactically

- A Scythe shares at most two sites with either retained family. Seed can share four with Bulb. None of the 91 Holds in the Scythe trio combined families. Four of 91 did in the Seed trio.
- The bots could complete a Scythe on 92 decisions in 50 games. On 90 of those decisions no other family could be completed. Seed was available on 49 decisions in 29 games. The bots took 55 of 92 Scythe opportunities and 24 of 49 Seed opportunities. Of the resulting Holds, 36/55 and 16/24 respectively won with that family. The clearest difference was how often the line was available.
- Center occupancy increased by 7.73 percentage points (+1.06 to +14.25). The winner already owned the center before completing 32 of 36 winning Scythes. Of 19 broken Scythe Holds, only five lost the center on the reply. Defending the outer part can suffice.
- Two Scythes can share four sites. The mover owned such a four on 54 decisions. Only four of 92 decisions offering Scythe had legal completions of two Scythes sharing four sites. One of those decisions led to a winning Scythe.
- In the [reply audit](scythe5-pressure.md), 176 decisions had a move exposing a forced win dependent on Scythe. On 15 there was exactly one safe choice. For Seed the counts were 63 and six. These counts measure legal alternatives in the positions actually reached. They do not identify intent.
- The experiment changes the number of placements as well as their geometry. Testing a single orientation and its rotations would return Scythe to five placements per side. Testing each orientation separately would also check for directional bias. Human readability remains untested.

## Examples in the recordings

Action numbers start at one. Keys are seed, seat swap and book. The exact proposed sites appeared in ten Holds and survived seven.

- **87100200-0-scythe5, actions 23–26.** P1 moves 14 to 15. The mirror needs 17, a P1 home site. After P2 moves 7 to 13, P1 moves 17 to 14 to complete the proposed Scythe. None of 17 replies breaks it.
- **87021104-1-scythe5, actions 102–105.** P2 owns 3, 14, 15 and 16, then moves 8 to 9. After P1 moves 21 to 24, swapping 9 with 0 completes Scythe without a capture or flip. All 11 replies lose.
- **87021100-0-scythe5, actions 88–91.** P1 moves 2 to 0. P2 finds the sole defense in five replies by swapping 16 with 14 and capturing at 13. P1 keeps the center and eventually wins by lockout at action 113.
- **87021100-1-scythe5, actions 56–61.** P2 completes Scythe by moving 16 to 1. P1 breaks it with the only defense in 26 replies. P2 rebuilds the same shape via 24. All seven replies now fail.

## Reproduction

[Full tables](scythe5-results.md) · [Overlap and center](scythe5-sites.md) · [Games](scythe5-games.csv) · [Exposing moves](scythe5-pressure.csv) · [New recordings](scythe5-recordings.zip) · [Archived controls](trio-recordings.zip)

Use this research branch's pinned checkout, which builds a disposable copy of the earlier client core. The live PR has since changed its pattern catalog. Both sides used exactplay minimax in release mode at 33,000 nodes and 650 iterations, with the four native emblems. The same 20 starter and 20 collector pairs played both seats. Eighty new games and 160 archived Bow and Seed controls yield 240 replays and 18,011 actions. Repeated pilots and a regenerated control were excluded. All capped games are retained. Intervals use 10,000 paired resamples within starter and collector groups, keeping both seats. Treat these as exploratory given the reused decks and repeated searches over patterns.

Run from research/flanks. For replay alone, replace the pilot and scoring commands with `python3 -m zipfile -e scythe5-recordings.zip out`. The runner reads both controls from trio-recordings.zip.

```sh
python3 build.py
WORKERS=2 python3 run.py --scythe5 --pilot
WORKERS=4 python3 run.py --scythe5
STUDY_PRESSURE=1 WORKERS=4 python3 run.py --scythe5 --replay
python3 five_report.py --scythe5 > scythe5-results.md
python3 horn_pressure.py --scythe5 > scythe5-pressure.md
python3 scythe_sites.py > scythe5-sites.md
```

---

# Crown and Bulb with Bow or Seed

**Research only. Keep unmerged.** Each trio uses the existing one-reply Hold,
J7 contacts, four native emblems and eleven-tile 22/22 decks. The four-pattern
control has Crown, Bow, Seed and Bulb. The Bow trio drops Seed and the Seed
trio drops Bow. Each trio has 15 legal placements per seat after home
exclusions. The control has 20.

## Findings

I would playtest Crown, Bulb and Seed first. It produced fewer shared finishes
while keeping the median length and Hold win count of the Bow trio. Human
readability is untested. Concentrated tactics depend on what we measure.
Each retained shape is important, but neither trio reliably increased the
rate of immediate threats or the concentration of wins on the two flanks.

| Per 80 games | Four | Bow trio | Seed trio |
|---|---:|---:|---:|
| Hold wins / lockouts / elimination wins / draws | 60 / 19 / 0 / 1 | 57 / 19 / 2 / 2 | 57 / 21 / 1 / 1 |
| Median actions | 67 | 70.5 | 70.5 |
| Captured tiles per 100 actions | 7.39 | 7.98 | 7.79 |
| Holds involving multiple families | 11 / 100 | 10 / 86 | 4 / 91 |
| Wins involving multiple families | 6 / 60 | 8 / 57 | 4 / 57 |
| Side-sector wins | 54 / 60 | 49 / 57 | 45 / 57 |
| Decisions with only one safe choice in the pressure audit | 17 | 19 | 18 |

Crown and Bow share four sites. So do Seed and Bulb. In the Bow trio, 10
of 22 Bow Holds also included Crown in that sector. Eight of 17 Bow wins
also credited Crown. In the Seed trio, only two of 24 Seed Holds included
Bulb and two of 16 Seed wins also credited Bulb.

In both trios together there were 63 broken Holds leaving the attacker another
turn. The attacker could start another Hold 25 times, did so 20 times and won
on the very next reply 18 times. Ten of the 20 used only original placements.
These are observations under the existing survival rule. No alternative
adjudication or bot behavior was tested.

## Examples

- Bow trio, `87100200-1`, actions 40–43. P2 makes Bulb. The only defense
  swaps 22 with 24. Moving 21 to 4 flips 24 and gives P2 Crown and Bow.
  Both survive all seven replies.
- Seed trio, `87021110-1`, actions 60–63. P1 breaks Bulb by swapping 19
  with 22. P2 can now make any family. Moving 4 to 24 flips 22 to restore
  Bulb and claim Crown. Both survive both replies.
- Bow trio, `87021102-0`, actions 76–79. P1 captures the tile on 9.
  P2 moves 17 to 9, restoring the exact Bulb. No defense remains.

## Evidence and reproduction

[Results and intervals](trio-results.md) · [Games](trio-games.csv) ·
[Concentration and overlap](trio-sites.md) · [Defensive pressure](trio-pressure.md) ·
[After a broken Hold](trio-replies.md) · [New recordings](trio-recordings.zip)

Both trios used the 20 starter and 20 collector pairs from the five-tile
study in both seat orders. All 160 new games and 80 archived quartet controls
were replayed. Repeated pilots and a regenerated control were excluded.
Both bots used exactplay minimax with 33,000 nodes and 650 iterations.
The intervals use paired resampling and are exploratory.

From `research/flanks` with the repository Rust toolchain and Python 3.12,
run the following in a fresh output directory. For replay only replace
the pilot and scoring commands with `unzip trio-recordings.zip -d out`.
The control comes from `five-recordings.zip`. Recording keys use
`quartet`, `trio` for the Bow trio and `seedtrio` for the Seed trio.

```sh
python3 build.py
python3 run.py --trio --pilot
WORKERS=4 python3 run.py --trio
STUDY_PRESSURE=1 WORKERS=4 python3 run.py --trio --replay
python3 five_report.py --trio > trio-results.md
python3 horn_pressure.py --trio > trio-pressure.md
python3 trio_sites.py > trio-sites.md
python3 trio_replies.py > trio-replies.md
```

---

# Horn on J7 with 22/22 decks

**Research only. Keep this draft unmerged.** The [matched results](horn-results.md) cover 160 new games and 80 replayed five-family controls. No change to the game client, production catalog, bot policy or deck rules.

| Five-site patterns | Previous five | Full six | Reduced four |
|---|---:|---:|---:|
| Eligible placements per seat | 24 | 34 | 24 |
| Hold wins / lockouts / draws | 50 / 28 / 2 | 52 / 27 / 1 | 50 / 26 / 4 |
| Median actions | 65.5 | 60.5 | 56 |
| Captured tiles per 100 decisions | 7.57 | 7.38 | 7.43 |
| Holds involving multiple families | 9 of 82 | 11 of 90 | 2 of 74 |
| Horn wins / Horn as sole surviving family | — | 26 / 19 | 25 / 25 |
| Trident wins / Trident as sole surviving family | 1 / 0 | 3 / 1 | 4 / 4 |

The previous five are Crown, Bow, Seed, Bulb and Trident. Full six adds Horn.
Reduced four keeps Crown, Horn, Bulb and Trident. Comparing the two new
suites tests removing Bow and Seed together. Each game uses the same hand
assignment and seed across all three suites, with 20 starter pairs and 20
collector pairs played in both seat orders. The release build uses exactplay
minimax for both sides at 33,000 nodes and 650 iterations with four workers.
The two repeated pilots and a byte-identical control rerun are excluded.

Horn occupies 11, 12, 14, 15, 13 or its reflection with 10 replacing 15.
Rotate both eight ways and exclude placements touching the player's own home.
The study uses the Wheel slot for Horn inside the disposable build. Replay
independently checks the masks from rotated coordinates for both seats.
The two side diamonds account for four of the ten eligible Horn placements
and [21/26 and 22/25 of its wins](horn-sites.md). Horn was the only family
offering an individually unbreakable claim on 18 and 20 decisions.

The reduced suite preserves a separate winning role for all four families
while reducing shared claims. Its starters won by Hold in 21/40 games and
its collectors in 29/40, compared with 26/40 in each group for full six.
There were four turn-limit draws in reduced and one in full. The paired
95% intervals for reduced minus full span −17.50 to +12.50 percentage
points for Hold wins and −0.88 to +0.91 for captured tiles per 100 actions.
These data support trying the smaller book for readability, with no clear
evidence that it increases captures. The bots do not measure human legibility.

## Defensive choices

The [reply audit](horn-pressure.md) found at least one legal move that
would concede a forced win dependent on Horn at 127 decisions in 49 full
games and 146 decisions in 45 reduced games. There was exactly one safe
action at 15 and 17 of those decisions respectively. Trident created
analogous pressure at 11 decisions in eight full games and 20 decisions
in eleven reduced games. Two reduced positions had a single safe choice
under Trident pressure. This measures local tactics, without attributing
intent or evaluating longer lines.

## Replay examples

- Full six, `87021100-0`, actions 105–108. P1 passes up 0 to 11 with two
  breaking replies among 15. A friendly swap and P2 moving from 5 to 24
  leave the same finish with zero breaking replies among 13.
- Reduced four, `87100202-1`, actions 65–67. P1 moves to 10. P2 moves
  from 6 to 8 and flips 10 for mirrored Horn. None of 20 replies can
  break Horn. A Bulb alternative could be broken by three of 25 replies.
- Full six, `87021104-1`, action 66. A swap from 7 to 10 captures one
  tile and flips another, completing Horn against all 18 replies.

## Reproduce

From `research/flanks`, use the repository Rust toolchain and Python 3.12.
Use a fresh output folder for new simulations. For replay alone, replace
the pilot and scoring commands with `unzip horn-recordings.zip -d out`.
The runner reads the five-family controls from `five-recordings.zip`.

```sh
python3 build.py
python3 run.py --horn --pilot
WORKERS=4 python3 run.py --horn
STUDY_PRESSURE=1 WORKERS=4 python3 run.py --horn --replay
python3 five_report.py --horn > horn-results.md
python3 horn_sites.py > horn-sites.md
python3 horn_pressure.py > horn-pressure.md
```

[Per-game results](horn-games.csv) · [Tactical audit](horn-pressure.md) ·
[Alternative moves](horn-pressure.csv) · [Recordings](horn-recordings.zip)

---

# Five-tile patterns with and without Trident

**Research only. Do not merge.** This study runs in a disposable copy
of J7 at `9730f467` from #283. No changes to the client, hosted play or
the default book. The runner and archives are local to this directory.

## Decision

**Keep Crown, Bow, Seed and Bulb for five-tile playtesting. Leave Trident
out.** The four-tile Cudgel book still has the strongest evidence for a
game centered on pattern victories. These are matched simulations with
one bot policy. Human readability remains an open question.

| Result in 80 games per book | Four tiles | Five tiles | With Trident |
|---|---:|---:|---:|
| Median actions | 39.5 | 67 | 65.5 |
| Hold wins / lockouts / draws | 75 / 5 / 0 | 60 / 19 / 1 | 50 / 28 / 2 |
| Lockouts without a single Hold started | 3 | 15 | 23 |
| Captures per game | 3.21 | 5.35 | 5.70 |
| Captures per 100 decisions | 7.15 | 7.39 | 7.57 |
| Decisions offering a capture | 21.10% | 27.34% | 26.68% |
| Capture taken when offered | 32.32% | 25.65% | 26.68% |

The five-tile book averaged 27.46 additional actions per game
(paired 95% interval +20.64 to +34.45). Bots had more opportunities
to capture and took a smaller share of them. Captures rose by 2.14
per game but just 0.24 per 100 decisions (−0.68 to +1.27). Of the
17 decisions where a capture could clear a blocked one-away pattern
and preserve the rest, the bot chose it six times. Three led to a
Hold on that exact shape by the next own turn.

Crown, Bow, Seed and Bulb shared the wins more evenly, contributing
to 16, 16, 14 and 20 games respectively. Multiple claims can survive.
Twenty of 33 Crown Holds involved a flip gain, compared with just one
of 31 Bulb Holds. The four-tile book and five-tile book differ in
geometry and placement counts as well as size.

Adding Trident raised lockouts by 11.25 percentage points (paired
95% interval +1.25 to +21.25). The difference was concentrated in
collector games, where lockouts rose from 8 to 16 out of 40. Starter
lockouts rose from 11 to 12 out of 40. Trident was finishable in 13
games and started four Holds across 23 decisions offering it. Each
of its four unbreakable opportunities coincided with another
unbreakable family. Its only victory was shared with Seed.

* In `87021102-1-quartet`, P1 moved 1 to 0 on action 47, removing
  the blocker at 3. On 49 P1 moved 0 to 3 and started Bulb. P2
  found the only defense in seven replies, moving 8 to 0 and
  capturing at 3. P1 rebuilt the same Bulb with 18 to 3 on 53.
  Neither remaining reply could break it.
* In `87100232-1-trident`, P1 moved 10 to 9 on action 105. Seed and
  Trident both survived either reply. The two shapes shared sites
  9, 11, 12 and 14 and differed only at 16 versus 8.

[Full paired tables](five-results.md) · [Game data](five-games.csv) ·
[160 new recordings](five-recordings.zip)

## Books and geometry

The matched control is the four-tile **Cudgel** book from the earlier
studies. Both experimental books change all four formations at once.
They keep the one-reply Hold rule, home exclusions, J7 contacts, four
native emblems, eleven-tile decks and 22/22 limits. Only the last
comparison isolates the effect of adding Trident.

| Five-tile family | Confirmed example in path order | Eligible per seat |
|---|---|---:|
| Crown | 10, 11, 13, 14, 15 | 5 |
| Bow | 10, 11, 12, 14, 15 | 5 |
| Seed | 9, 11, 12, 14, 16 | 5 |
| Bulb | 9, 11, 13, 14, 16 | 5 |
| Trident | 8, 9, 11, 12, 14 | 4 |

Crown runs from tip to tip. The offset version beginning on a shoulder
is excluded. Bow moves the middle site inward. Seed and Bulb turn the
two endpoints inward as well, with the middle respectively inside or
outside. Trident connects three successive shoulders via two adjacent
petals. None needs site zero. Occupation order is free.

The two new books use `quartet` and `trident` in recordings. The Rust
study reuses the core's mask machinery and existing family slots.
[The independent check](five.py) rotates these exact examples in board
coordinates and excludes home sites for each seat. Every replay checks
all 20 or 24 eligible placements per seat and compares the actual hands
to the controls. The older starter controls retain their original
`rim` identifier. Both sets of controls use the same four-tile Cudgel.

## Design and audit

The 20 starter pairs from the Scythe comparison and 20 collector pairs
from the Cudgel comparison play each book in both seat orders. Reuse
all 80 control recordings. Score 160 new games. The same exactplay
minimax bots search the live book at 33,000 nodes and 650 iterations
on both sides. No tuning, depth probe, retries for unfavorable games or
early stopping. The pilot repeats both new books at seed 760012 and
regenerates a collector control byte for byte. These runs are excluded.

At replay the runner applies every legal move using the core. An offer
counts once per decision if any action removes an opposing tile.
Conditional selection counts decisions with a capture divided by
decisions offering one. Captures per 100 decisions count tiles, so a
multi-capture counts more than once in that measure. The stricter
clearance measure requires a one-away shape with its gap occupied by
the opponent before play, removal on that very site and preservation
of all the other sites. Moving a blocker away or flipping it does not
qualify. This excludes indirect pressure and preparatory captures
earlier in a sequence. A Hold counts only if the defender gets a reply.

## Reproduce the five-tile comparison

Use the repository Rust toolchain and Python 3.12. From this directory
with a fresh output folder, run the following commands.

```sh
python3 build.py
python3 run.py --five --pilot
WORKERS=4 python3 run.py --five
python3 run.py --five --replay
python3 five_report.py > five-results.md
```

To replay the supplied recordings, replace the pilot and scoring commands
with `python3 -m zipfile -e five-recordings.zip out`. The runner reads
the 80 controls directly from `abc-candidates.zip` and `collector-games.zip`.
Resuming a scoring run verifies games already in `out`. Four workers is
the global ceiling used on the benchmark machine.

---

# Cudgel versus Short Arc with collector decks

Research only. Do not merge. The client and its default pattern book stay unchanged.
Cudgel is the new name for Rim, four consecutive sites on the outside boundary.
The original archives and machine identifiers retain `rim` so their replays remain
reproducible. The new study uses `cudgel` for that exact set of placements.

## Recommendation

**Playtest Cudgel as the fourth pattern.** In 40 games per book, it won
13 games versus four with Short Arc. The paired change in win share was
+22.5 percentage points (95% interval +10 to +37.5). Nine Cudgel wins
had no other winning family. In six, Cudgel was the only family the
winner could legally complete on the decisive turn. Short Arc had three
sole-family wins and zero wins with that stricter condition. An
unbreakable finish was available in 14 games for Cudgel and seven for
Short Arc. In `87100208-1-arc` and `87100226-0-arc` the bot preferred
an immediate lockout to a winning Short Arc.

The collector games support a stronger flank route. They give little
evidence of a change in captures per decision. Seed still contributed
to 24 of 40 wins with Cudgel, up from 19 with Short Arc. Diamond shared
four of its five wins with Cudgel. Check whether players recognize both
claims, especially when a reply can break just one.

Emblem specialists went 15–1 in the Cudgel book and 13–2–1 with Short
Arc. Seven of the 13 Cudgel wins went to that style. Excluding its
matchups leaves five Cudgel wins versus one Short Arc win across 24
games per book. This split is exploratory. Other styles still used
emblems, and each style bundles many construction choices. No single
ability can be credited for the results.

## Collector protocol

Both bots play J7 on the #283 core at `9730f467`. Keep Crown, Diamond, Seed
and the one-reply Hold rule. Swap only Short Arc (14 legal placements per
seat) for Cudgel (10). Both minimax bots search the active book using
exactplay, 33,000 nodes and 650 iterations. No depth probe or tuning.

Five construction styles play a round robin. Each of the ten matchups
gets two fresh pairs of decks. Each pair plays both seats under both
books for 80 games. Seeds 87100200 through 87100239 generate 40 independent
inventories. Each pair uses its even seed for play. A separate pilot pair
at 87100000 was played twice per book to check determinism and excluded.

Each inventory contains 4,096 samples from the J7 core tile generator.
The optimizer chooses eleven distinct prints under the client caps of
22 cost, 22 movement, five rings per color and six each of braid, bead
and zag. Every hand goes through the client validator. Matching IDs
across seats or duplicates within either chosen hand fail the run.
The client abilities are Crescent Moon, Carving, Blocker and Rosette.
This is a stress test of optimized preferences, with no guarantee these
are optimal decks or typical player collections. The earlier thirteen-emblem
research rules are outside this comparison.

The optimizer rewards movement, preferred colors, ring count, triangle
marks and ability diversity. Style weights in [collectors.py](collectors.py)
favor single normals, braid density, attacks with beads and zags,
active emblems or mixed coverage. No objective uses game outcomes or
the selected pattern book. Rosette can bring the physical ring count
above the construction budget. All forty hands spent 22 movement.

The table averages the eight fresh hands built for each style. Active
emblems exclude the Rosette discount.

| Style | Cost | Movement | Rings | Normals | Braids | Beads | Zags | Active emblems | Rosettes |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| Normal | 20.88 | 22.00 | 14.75 | 14.62 | 0.00 | 0.00 | 0.12 | 6.12 | 0.00 |
| Braid | 22.00 | 22.00 | 25.50 | 12.25 | 6.00 | 2.12 | 5.12 | 0.75 | 4.25 |
| Attack | 22.00 | 22.00 | 19.00 | 4.50 | 2.50 | 6.00 | 6.00 | 4.25 | 1.25 |
| Emblems | 22.00 | 22.00 | 11.12 | 9.88 | 0.75 | 0.00 | 0.50 | 10.88 | 0.00 |
| Balanced | 22.00 | 22.00 | 24.25 | 21.00 | 1.12 | 1.00 | 1.12 | 0.62 | 2.88 |

Two recorded examples show the difference between independent and shared
claims.

* In `87100208-1-cudgel` the braid deck moved 7 to 4 on action 40. Only
  Cudgel was available. None of nine replies could break sites 23, 24, 2
  and 4. P1 moved 3 to 14 and P2 won.
* In `87100212-1-cudgel` the balanced deck moved 16 to 13 on action 27.
  That completed two Cudgels along 10, 11, 13, 14 and 15, plus Diamond
  and Crown. None of ten replies could break any of the four claims.
  This is one win, counted under three families.

## Reproduction

Use the repository toolchain and Python 3.12 from this directory.
[collectors.json](collectors.json) freezes both inventories' selected
hands per matchup, including the pilot. Regenerating the manifest with
`OPENBLAS_NUM_THREADS=1 python3 collectors.py` requires SciPy 1.17.0.
The supplied manifest needs only the standard library.

```sh
python3 build.py
python3 run.py --collectors --pilot
WORKERS=4 python3 run.py --collectors
python3 run.py --collectors --replay
python3 report.py --collectors > collector-results.md
```

For replay only, replace the pilot and scoring commands with
`python3 -m zipfile -e collector-games.zip out`. Scoring reuses and
validates completed games, so start with a fresh output directory to
rescore all games. Replay validates tile identity, legal action indices,
state hashes, captures, flips, Holds and results. The report checks every
placement against the perimeter and enumerates replies from the replay.
See the [paired results](collector-results.md), [games](collector-games.csv),
[placements](collector-placements.csv) and [recordings](collector-games.zip).

---

# Earlier starter comparison of Short Arc, Scythe and Cudgel

Research only. Do not merge. This extends the original [five-tile Flanks study](#flanks-versus-short-arc).
No code or configuration outside the research directory changes.

## What to playtest

**Try Cudgel first for a dedicated flank route.** Four consecutive sites along
the outside won 10/40 games, nine as the sole winning family. Short Arc
and Scythe won six each. Crown or Cudgel won 15 distinct games, compared
with eight for Crown or Scythe and eight for Crown or Short Arc. Seed
still led all three books. The Cudgel win share difference from Short Arc
was +10 percentage points (paired 95% interval −7.5 to +25). These are
exploratory results. That study used starter decks. Human readability remains untested.

**Scythe works as a four-tile pattern.** It offered a legal finish in 14
games, up from two for the earlier five-tile Flanks. On 26 of its 32
finish decisions no other family was available. Owning three eligible
tips offered a choice of Crown or Scythe through those tips only once in
23 decisions. The shared base rarely created a fork. Games averaged 58.6
actions versus 51.0 with Short Arc (paired difference +7.6, interval −3.5
to +18.2). The one 200-action draw is included.

Two examples from the [recordings](abc-candidates.zip) show how flips
worked with the new patterns.

* In `87021104-1-scythe`, P2 completed Scythe through 20 on action 86
  and through 23 on 88. P1 broke each one. On 90, P2 swapped 22 into 19
  and flipped 22 back. The two shoulders now shared tips 19, 22 and 24.
  P1's only legal reply left both claims intact.
* In `87021132-0-rim`, P1 moved 2 to 7 on action 61 and flipped 10,
  joining sites 5, 7, 8, 10, 11 and 13 into a continuous perimeter run.
  Four of 18 replies could break the first group of four. None could
  break either of the next two groups. All three survived the actual reply.

The bots took an unbreakable placement in 102 of 103 decisions where one
was available. On action 94 in `87021116-1-scythe`, P2 chose Recover
for an immediate lockout win instead of a winning Crown.

## Protocol

Use the exact J7 head-to-head core from #283 at `9730f467` with 22/22 limits.
In the disposable build only, the four-tile alternatives occupy the Arc slot.
They supply their own masks during game creation, so minimax plans for the
active pattern on both sides. Crown, Diamond, Seed and the one-reply Hold
rule stay fixed. The report independently reconstructs both new sets from
the perimeter, checks both seats against the engine and checks that the
other three families stay identical across books.

| Book | Fourth family | Example on the left side | Eligible per seat | Total per seat |
|---|---|---|---:|---:|
| A | Short Arc | 10, 13, 14, 16 on one printed circle | 14 | 30 |
| B | Scythe | Tips 10, 13 and 15 plus 11 or 14 | 10 | 26 |
| C | Cudgel | 10, 11, 13, 14 or any four consecutive boundary sites | 10 | 26 |

Reuse all 40 Book A control games from `games.zip`. Play 40 new games for
each candidate with the same 20 starter pairs, both seat assignments,
the same legal hands and the same search parameters. These are the hands
from the earlier exploratory review, so the comparison is not a holdout.
Repeat each candidate pilot on seed 760000 and reproduce one archived control
byte for byte before scoring. None of those checks adds to the sample.

A **finish** is a legal move that starts a Hold with a reply available.
Count the decision once per family even when several actions would qualify.
A family is independent on a decision when no other family can be finished.
To assess three-tip threats, count turns that start with all three eligible
tips held, and check which fourth sites can actually be completed through
those very tips. For simultaneous claims, assess all legal replies against
each exact set of sites. A win may credit multiple families. The sole-family
column credits just one family, even when both mirror images survive.

## Reproduce the three books

From this directory, use the repository toolchain and Python 3.12 on Linux.
The first archive includes the 40 A controls and the earlier five-tile games.
The latter are ignored in the A/B/C comparison.

```sh
python3 build.py
python3 -m zipfile -e games.zip out
python3 run.py --pilot
WORKERS=4 python3 run.py --abc
python3 run.py --abc --replay
python3 report.py --abc > abc-results.md
```

To use the supplied recordings, replace the scoring command with
`python3 -m zipfile -e abc-candidates.zip out`. Replay regenerates the
positions, verifies the events and enumerates the legal replies. See the
[paired report](abc-results.md) and [game table](abc-games.csv).
Use a fresh output directory after modifying the study. The four-worker
setting is a global ceiling for this comparison.

---

# Flanks versus Short Arc

Research only. Do not merge. Based on the J7 client candidate at `9730f467` in #283.
No selectable book, save format, hosted game or deployment changes.

## Recommendation

Keep Short Arc in Book A. The five-site outline looks simple, but this study found
few ways to make it. On the same 40 seat assignments, Short Arc could be completed
in 17 games and won six. Flanks could be completed in two and won one. The largest
difference came before the decision to finish. The bots were one site short on
210 of 2,039 decisions with Short Arc and only 13 of 1,969 with Flanks. A legal
finish was available 1.52 versus 0.10 times per 100 actions, a paired change of
−1.42 [−2.25, −0.73]. Two Flanks offers give very little information about preference.

Seed was part of 21 wins in Book A and 26 in the alternative, including one shared
with Diamond. The study is too small to establish a shift toward Seed, a capture
increase, a lockout difference or a reliable change in game length. See
[all paired intervals and family counts](results.md). The minimax bots took an
unbreakable claim on all 67 decisions where one was available. Their ability to
set up long routes, the behavior of specialist decks and human recognition remain
open questions.

A follow-up could keep the same boundary line and require four consecutive perimeter
sites instead. On either side three adjacent home sites are excluded, leaving a run
of 13 sites and ten possible four-site windows. This version has not been scored.
For the existing book, a printed-circle highlight on inspection could help people
follow a Short Arc without changing its rules.

### Three recorded positions

- **An unexpected flank.** In `87021106-0-flanks`, before action 41, Player 1 held
  2, 22 and 23 on the right. Moving 1 → 4 surrounded and flipped 24, completing five
  sites from three. None of seven replies could break it. Player 2 added at 6.
  This example also shows why recognizing a completed shape and anticipating a
  winning move can differ.
- **A breakable flank.** In `87021102-0-flanks` at action 62, Player 2 could
  move 13 → 4 to claim that same side. One of 12 replies would break it. The bot
  instead moved 2 → 12 and later won with Seed. This was the only other offer.
- **A Short Arc on the other side.** In `87021102-1-arc` at action 27, a swap
  from 15 to 13 armed 10, 13, 14, 16. Player 2 added at 6. The arc survived.
  This is placement 3 of 14 on the Short Arc comparison card.

## Question and design

Can five consecutive sites on the perimeter replace Short Arc as a distinct winning route?
A Flank uses the two shoulders **between** three adjacent outer tips. For example,
the left edge runs 10 → 11 → 13 → 14 → 15. Crown on the same side uses
10, 13, 15 and the inner site 12. The old Double Triangle generator already describes
the requested five sites exactly. No extra central tile or petal is required.

The release build of the study uses the current core in a disposable directory.
It substitutes Double Triangle for Arc in the Book A family list only in the treatment
process. Both arms use J7, the same 22 cost and 22 movement limits and the same
Crown, Diamond and Seed. Standard home exclusions leave 14 Short Arcs or 5 Flanks,
reducing the total from 30 to 21 placements per side. This tests the whole replacement.
Piece count, location and number of placements change together.

- Twenty independent pairs of starter seeds (87021100 through 87021139 in order).
  Pick once per pair with the stock heuristic, validate all eleven tiles and swap
  those exact hands for the reverse game. The lower seed drives play in all four games.
  These are ordinary generated hands. The experiment does not cover curated counters.
- Both seat orders with both books give 80 scored games. Two unscored pilots used
  760000 and 760001. Four workers maximum, one process per game. No replacements.
- Exactplay minimax on both sides. 33,000 nodes, 650 iterations, no depth probe.
  Both evaluation and search consult the active book. No tuning for five-tile threats.
- Count legal completion offers and chosen Holds once per decision per family.
  A geometric near miss can be blocked or unreachable. Simulate each legal finish
  and every legal reply to identify unbreakable placements. A reply must dislodge
  at least one site from that exact claim. Other claims are evaluated separately.
- Replay uses legal indices from the opening seed. Compare both hands, legal action
  counts, actions, post-action hashes, removals of opposing tiles, gains from flips,
  threats, legal finishes, armed masks and terminal result. Search is skipped on replay.

## Reproduce

From this directory with the repository toolchain and Python 3.11 or newer on Linux.

```sh
python3 build.py
WORKERS=4 python3 run.py
python3 run.py --replay
python3 report.py > results.md
python3 compare.py
```

The runner resumes validated recordings in `out`. For replay without scoring,
replace the second command with `python3 -m zipfile -e games.zip out`.
The summary is in [results.md](results.md) and [games.csv](games.csv).
Open the generated `out/Flanks.html` locally to compare the geometry and inspect
a recorded winning move. The first card shows the left-edge example. The second
card turns with it. Legal reply counts are in `out/opportunities.json`.
The binary and derived replay frames are disposable. Use a fresh output directory
after changing the deck generator, rules, search policy or budget.
