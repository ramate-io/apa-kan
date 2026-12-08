# Capture forced-ADD (`--ruleset capture-forced-add`)

A capture-e variant whose only extra rule is: **on your turn, if a legal
ADD is available, you must ADD**. Other action types (MOVE, SWAP, FLIP,
CLAIM, RECOVER) are illegal that turn. The goal is to stop empty-spawn
MOVE/SWAP shuffling and push tiles onto the board instead of sitting in
a fortress.

`--ruleset capture-forced-add` is capture-e plus
`forced_add_on_free_spawn`. The flag is also a standalone toggle
(`--forced-add-on-free-spawn on|off`); later flags override the preset,
so `--ruleset capture --forced-add-on-free-spawn on` is the same bundle.

Play:

```bash
cargo run -p apa-kan -- --ruleset capture-forced-add
```

## What binds

The rule binds if and only if [`Game::legal_adds`] is non-empty. That is
already "you have a free spawn and a legal ADD":

- **Free spawn** = an empty node in the side-to-move ADD dest set
  (`Game::add_spawns`). Under team spawn (capture-e) that is your 4-node
  diamond (two spawn-ring nodes, one inner, one outer tip), not the
  opponent's diamond and not the other six open spawns. Occupied nodes
  — own or enemy, even overwhelmed — are not free. CLAIM/capture has to
  clear them first.
- **Legal ADD** also needs a bench tile, usable budget (unlimited spawn
  under capture-e, so this is "bench non-empty"), and that the ADD is
  not a banned suicide (`strict_suicide_add` on capture-e: the added
  tile may not die unless the same action also removes an enemy tile).

## When it does not bind

These are the designed exceptions, not bugs:

1. **Every ADD would be a banned suicide.** The suicide ban already
   removed them from `legal_adds`, so the force does not apply and
   MOVE/SWAP/CLAIM/RECOVER stay legal. You are not required to throw a
   tile away.
2. **Empty bench** (no tile to place), including "tokens but nothing to
   spend them on". RECOVER can restock the bench; the next turn then
   binds if a spawn is still free.
3. **Every dest in your ADD set is occupied.** Sitting on your own
   diamond dodges the rule. That is a possible clog; the benchmark
   measures whether bots do that or actually leave.
4. **Opponent empty dests** under team spawn do not count as your free
   spawn. You cannot ADD there, so they cannot force you.

Team-spawn's existing "first three ADDs are forced" still applies in the
opening. After that, this rule keeps forcing ADD whenever a diamond
node is empty and a non-suicide ADD exists.

CLAIM of an overwhelmed tile on your diamond is **not** an exception:
if another dest is free and a legal ADD exists, you must ADD rather
than CLAIM. Freeing a spawn is only legal when the rule does not bind.

Pass is never offered while a legal ADD exists (`no_moves_loses`).

## Search

Bots are unchanged. They see the restricted `legal_actions` set and the
existing capture-score leaf (`eval_capture_score=250` in exactplay). No
playstyle hints.

## JSONL

`forced_add_on_free_spawn` is written when on and omitted when off.
Older logs replay with the force off.

Light H2H vs capture-e (same binary, seed 300, 150 games, permute twins)
is in `RESULTS.md`.
