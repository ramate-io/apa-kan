# Capture-e / capture-f mark routing (t301u)

`--ruleset capture-e`, `capture-f1` and `capture-f2` are capture-d with a
different shared-graveyard routing table. Since t310u capture-e is the
default capture game: `--ruleset capture` and `--ruleset capture-score`
select it. `--ruleset capture-d` keeps the old shared routing so its
benchmarks replay. Full capture-d definitions are in `../team_spawn/RULES.md`.

Playing capture-d, Liam saw bots self-capture heavily on color-permuted
(similar-color) decks, "almost like they don't want to play", and thought
every capture was going into the player's hand.

**That second observation is not a bug.** Under `--mark-capture-routing shared`,
the acting tile's mark routes each removal (CLAIM has no acting tile and
routes as triangle; Pass and RECOVER never remove a tile):

| acting tile | opponent tile | own tile |
|---|---|---|
| triangle | shared graveyard | **hand** |
| dot (circle) | **hand** | shared graveyard |

In the committed `cc_all` / capture-d 150-game cell, 60.3% of removals go to
hand and 39.7% to the shared graveyard. The largest single flow is triangle
self-capture → hand (1,014 of 2,465 removals, 41%). On the permuted twin it
is 1,314 of 2,951 (45%), and self-captures rise from 9.47 to 12.14 per game.
The shared pile stays small because RECOVER drains it (~5.5–6.3 per game),
so a human watching hands grow can easily think "everything goes to hand."
This is the same free pass already flagged on #113: a triangle can capture
its own tile back into hand.

## New routing (graveyard stays shared)

CLAIM still routes as triangle (it removes a tile but has no acting tile;
kept as-is for now, t310u). Pass and RECOVER never remove a tile. RECOVER
still takes the oldest shared tile; the taker owns it.

**Scoring does not depend on destination.** Each opponent tile removed still
scores 1 for the capturer, including discarded tiles. Self-captures never
score. A discarded tile is removed from the game (not hand, graveyard, or
tokens).

| preset | `--mark-capture-routing` | triangle opp / self | circle opp / self |
|---|---|---|---|
| capture-d | `shared` | gy / hand | hand / gy |
| capture-e | `e` | discard / gy | gy / discard |
| capture-f1 | `f1` | gy / discard | discard / discard |
| capture-f2 | `f2` | discard / discard | gy / discard |

- **capture-e:** Liam's split. Triangle permanently removes opponent tiles
  and sends self-captures to the shared pile (recoverable by either player).
  Circle is the inverse.
- **capture-f:** every self-capture is discarded. f1 vs f2 swap which mark
  is the harder opponent capture (discard = gone) vs the softer one
  (graveyard = recoverable). Liam did not specify which mark should be
  harder, so both assignments are cells.

Bots are unchanged: only the rules change.
