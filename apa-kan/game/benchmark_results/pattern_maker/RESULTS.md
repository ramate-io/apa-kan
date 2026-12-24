# RESULTS — Pattern Maker 2,400-game H2H (#139)

**2,400 / 2,400 PASS.** Sixteen cells × 150 unique seeds, replayed on
`PATTERN_MAKER_ENGINE_SHA` `0764b6396cb25146d3288c5d027a1a3cde34e5e4`
(PR #154, `cursor/pattern-maker-integration-139`). Zero missing, extra,
duplicate, schema, or replay errors. No new benchmarks were run. Live
defaults were not changed.

This PR records the completed matrix and a qualitative reading of the
decompressed JSONL. It does not retune rules. Unfavorable findings are
kept.

## Pin, provenance, validation

| pin | value |
|---|---|
| Results branch | `cursor/pattern-maker-results-139` |
| Base | `0764b6396cb25146d3288c5d027a1a3cde34e5e4` (`cursor/pattern-maker-integration-139`, PR #154) |
| Binary | `cargo build --release --no-default-features -p apa-kan --bin apa-kan-h2h` |
| Seeds | pairing 0: **300–374**; pairing 1: **10300–10374** |
| Seed caveat | Two pairing-index × 10_000 blocks, **not** 75 verified seat swaps |
| Light CLI | `--pairings minimax:minimax,minimax:minimax --games 75 --seed 300 --same-deck on --pick search --search-profile exactplay --zags on --zag-mismatch sum --budget nodes:33000,iters:650 --no-depth-probe --jobs 4` |

Cell directories were checked out **only** from these origin tips (SHA
verified against `origin` before checkout). No engine, rules, scripts, or
live defaults were merged.

| origin branch | tip SHA | cells |
|---|---|---|
| `cursor/pm-2400-pairs-add-two` | `7cc5d6cdf920a1ba60842949172062d64f7c7843` | `pairs_add_two` |
| `cursor/pm-2400-pairs-add-two-perm` | `a71b887b6033e929ba0b3283b3a4e12e19b2a822` | `pairs_add_two_perm` |
| `cursor/pm-2400-pairs-two-perm` | `e82f401df04c84750c4b0e429a56a18af5e04eab` | `pairs_two_perm` |
| `cursor/pm-2400-pairs-two` | `54b95ac0651ad295d6a77f762c6548b201e36e72` | `pairs_two` |
| `cursor/pm-2400-hold-perm` | `440aef05517407f66d2a0b83db231f4d69c6084a` | `hold_perm` |
| `cursor/pm-2400-double-hold` | `c1f1926acf2e5d5f6e175049ff3dba6926826550` | `double`, `hold` |
| `cursor/pm-2400-pp-bp-pap` | `bb8d99954ec8c0b5042de9b77dcbd9e55d1bf4a8` | `pairs_perm`, `book_perm`, `pairs_add_perm` |
| `cursor/pm-2400-dp-cp-book` | `e868facbfe7d03a18377a94266de1a814150e408` | `double_perm`, `challenger_perm`, `book` |
| `cursor/pm-2400-p-ch-pa` | `4d30ab4e1da243716d5b568dc90077b744424d29` | `pairs`, `challenger`, `pairs_add` |

Some workers recorded `run_meta.txt` `git_sha` values other than
`0764b63` (they started before the schema-alignment commit on the same
stack). Replay on `0764b63` is the source of truth:

```
target/release/apa-kan-h2h validate --log cells/<cell>/games.jsonl.gz \
  --cell <cell> --games 75 --seed 300 --pairings 2
# 16 ×  n=150/150 unique_seeds=150 missing=0 extra=0 dup=0 schema=0 replay=0 PASS
# total 2,400 / 2,400 PASS
```

Raw dump: `runs/VALIDATE_ALL.txt`. Aggregate compare:
`runs/COMPARE.txt`. Gzip hashes: `runs/SHA256.txt`.

## Headline 16-cell table (n=150)

Order is treatment order (`MANIFEST.json`), not the tool's alphabetical
`COMPARE.txt`. `obj` = pattern / pattern_hold / double_pattern combined.
Family counts are **hits**, not games (see below). `center_in_win=0` on
every cell.

| cell | P1 W-D-L | ends | med / p90 | ≤12 / ≤20 | families | home_ADD / 2-home | must_add bind / forced / ADD_forced | hold conv† / broken | double 1c / Nc | forks (10) | sha256 |
|---|---|---|---|---|---|---|---|---|---|---|---|
| `pairs` | **110-0-40** | pattern 139, lock 11 | 16 / 38 | 38 / 107 | C122 T17 | 42 / 134 | 0 / 0 / 0 | — | — | 10 geo, 1 legal, **1 unav** | `db0e2e73e8026f086d08604fe1c12185ec4321f49d54d4159f86fd1e4d1070e0` |
| `pairs_perm` | 102-0-48 | pattern 137, lock 13 | 16 / 40 | 38 / 91 | C117 T20 | 51 / 131 | 0 / 0 / 0 | — | — | 10 geo | `d249ffecaf53f155bd8f9cac2700ea7f670438e69b723625a3d23b710a53cae4` |
| `pairs_two` | **119-0-31** | pattern 136, lock 14 | **10 / 15** | **122 / 142** | C123 T13 | 3 / 133 | 0 / 0 / 0 | — | — | 10 geo | `8b2db99fa0afc55932baa82ec865ec8e04b5d21cf20583603a14152522a08bba` |
| `pairs_two_perm` | 111-0-39 | pattern 125, lock 25 | 11 / 15 | 110 / 141 | C113 T12 | 5 / 121 | 0 / 0 / 0 | — | — | 9 geo, 1 unav, 1 none | `79635146e27ec2b49ebd890112d29cd43f8ee80904e4c87cf973eedf49d1d8d8` |
| `pairs_add` | **125-0-25** | pattern 134, lock 16 | 14 / 27 | 65 / 121 | C110 T24 | 11 / 129 | 799 / **8** / **11** | — | — | 10 geo, 1 unav | `b76f624833920499c712fb1c1fc524c431d3dbb9bca824954b6cf810999d353e` |
| `pairs_add_perm` | 114-1-35 | pattern 139, lock 10, rep 1 | 16 / 28 | 54 / 123 | C114 T25 | 17 / 134 | 861 / **15** / **17** | — | — | 10 geo, **2 unav (302, 10303)** | `0cfc7599b9cef588651e8766656b5b5f1b6c70dcd7745c5269e29a67cf6c92ca` |
| `pairs_add_two` | **127-0-23** | pattern 136, lock 14 | **9 / 16** | **120 / 143** | C123 T15 | 5 / 133 | 623 / 5 / 5 | — | 1 / 0‡ | 10 geo, 1 legal | `169dc8447df3b7b0678ae0f51b8f375dc4ecb07674a61093a7c3b62efe7ddddb` |
| `pairs_add_two_perm` | 122-1-27 | pattern 128, lock 21, rep 1 | 10 / 16 | 118 / 144 | C119 T11 | 4 / 123 | 675 / 4 / 4 | — | 1 / 0‡ | 10 geo, 1 legal, 1 unav | `ca6023fa16b5a155b84e6348dfd3604a77363b664bbf840f736c16c7d053b8b2` |
| `hold` | 94-0-56 | hold 124, lock 26 | 24 / 57 | 6 / 53 | C120 T11 | 4 / 115 | 0 / 0 / 0 | 248† / 201 | 3 / 1‡ | 10 geo | `06903cb701d593a94f247851f188e12fcf129aca6743b65fe7cbf0bc1bb354ab` |
| `hold_perm` | 89-0-61 | hold 110, lock 40 | 28 / 69 | 8 / 55 | C101 T17 | 13 / 106 | 0 / 0 / 0 | 220† / 139 | 4 / 0‡ | 10 geo | `9449764058f5caa9ea4484ae9f4ba9a756e060a4a64ab21546f14f22175b1387` |
| `double` | 87-1-62 | double 89, lock **60**, lim 1 | 43 / 91 | 0 / 13 | C173 T88 | 37 / 81 | 0 / 0 / 0 | — | **83 / 6** | 10 geo | `52d039686f5264ee7b725aa3fbdd7169948a310d15cd56f7624945568755d850` |
| `double_perm` | 84-1-65 | double 76, lock **72**, elim 1, lim 1 | 40 / 97 | 0 / 13 | C152 T74 | 31 / 71 | 0 / 0 / 0 | — | **74 / 2** | 10 geo | `43e7ec106e334693d66a24adf8a99a4e20bea3aa5e3470b3f0147e458da0b93e` |
| `book` | 101-0-49 | pattern 139, lock 11 | 17 / 36 | 39 / 100 | C114 T25 **S0** | 47 / 134 | 0 / 0 / 0 | — | — | 10 geo, 1 legal, 1 unav | `e61c882dd74b81f5e5556499d896e1c754241773055395093c67fd62f72bb1f6` |
| `book_perm` | 94-0-56 | pattern 132, lock 18 | 17 / 40 | 38 / 98 | C113 T19 **S0** | 58 / 126 | 0 / 0 / 0 | — | — | 10 geo | `478e8d03f44ddeb7579c4eefdb38cd626a5a33181310d8dfa139a7f3317dad87` |
| `challenger` | 84-2-64 | pattern 88, lock **60**, rep 1, lim 1 | 43 / 84 | 0 / 17 | W67 S13 B8 | 24 / **4** | 0 / 0 / 0 | — | — | 3 geo, 5 single, 2 none | `05ac6ccf2d4ebc7d10c149ff7534d9dcb6fe056c84d221f421f38036d2a7db42` |
| `challenger_perm` | 86-2-62 | pattern 81, lock **67**, lim 2 | 44 / 86 | 1 / 19 | W60 S16 B6 | 24 / **3** | 0 / 0 / 0 | — | 0 / 1‡ | 3 geo, 4 single, 3 none | `ace17e93123ce59929eed0a68ab3212b51fb16a132e9ade4af64b0ae0f0d3cb1` |

C = crescent, T = twins, S = constellation, W = wheel, B = bridge.
`must_add present=true` on **every** `--must-add off` pattern-pairs cell
because `must_add_would_bind` is filled even when the rule is off
(`SCHEMA.md`, PR #154 caveat). `GameLog.must_add` stays omitted until
`--must-add soft`.

† `hold converted` in `summary` / `pattern` **double-counts**: each
surviving hold is logged both as `end.pattern_hold_reason=survived` and
as an action `reply_survived`. Unique conversions = pattern_hold wins
(124 / 110). `broken` is action-level and can fire several times per
game.

‡ On instant cells, `double single_circle` / `multi_circle` is the
reconstructed “≥2 masks in `pattern_hits`” fallback, not a double-finish
win. `pairs_add_two` seed **10355** is one such 3-hit instant win, not a
`--pattern-finish double` game.

Occupancy (end snap): pairs-family diamond fill ~0.60–0.73; challenger
drops to ~0.49–0.50 and raises center occupancy to 0.17–0.24. Center is
**never** in a winning mask (`center_in_win=0` on 2,400 games; node 0 is
omitted from pattern detection).

Fingerprints (from `COMPARE.txt`): every cell 150 unique P1 and 150
unique P2. Base vs perm: shared_p1=150, drifted_p1=0, shared_p2=0,
drifted_p2=300. Compatible treatments (same deals, different rules)
share both seats. Permute twins drift P2 only, as designed.

Draft: 0 pick failures / resamples / repairs on every cell.

## `forced_wins` vs `ADD_forced_wins`

Seen on `pairs_add` (**8 vs 11**) and `pairs_add_perm` (**15 vs 17**).
These are two different counters, not a replay bug.

| metric | where | code | what it counts |
|---|---|---|---|
| `forced_wins` | `summary` `# must_add … forced_wins=` | `h2h.rs`: increment when `act.must_add_forced_win` | Engine flag set in `Game::apply` only if the rule was **bound**, the action was **ADD**, **and** the resulting status is `Won { reason: EndReason::Pattern, … }` |
| `ADD_forced_wins` | `pattern` `# must_add … ADD_forced_wins=` | `h2h_pattern.rs`: last action of a `status=="won"` game is `kind=="ADD"` with `must_add_bind` | Any won game that **ends** on a bound ADD, including lockout |

JSONL check:

- `pairs_add` engine flags (8): seeds **10304, 320, 326, 10332, 10340, 362, 10373, 10374** — all last ADD, all `reason=pattern`. Example **326**: P1 t12 `ADD to=19` with `bind` + `forced_win`, crescent `{15,19,20,21}`.
- `pairs_add` ADD-only extras (3): **307** (t15 P1 `ADD to=18`, `reason=locked_out`), **324** (t75 P1 `ADD to=17`, lockout after a RECOVER grind), **10356**.
- `pairs_add_perm` extras (2): **10356** and **10362**, both last bound ADD, both lockout.

So 11 − 8 = 3 lockout-ending bound ADDs; 17 − 15 = 2. The engine is
stricter (Pattern only). The pattern rollup is looser (any win). Neither
is “wrong”; they answer different questions. `SCHEMA.md` documents
`must_add_forced_win` as “this ADD won while the rule was bound” — the
engine implements that as Pattern-only.

## Why `crescent + twins` exceeds `pattern` wins

Family totals count **every** `end.pattern_hits[]` entry. Instant
two-pairs normally logs one hit per win (`pairs` 122+17 = 139 = 139
wins). Double-finish and a few instant overlays log several masks at
once.

| cell | pattern wins | crescent + twins | hit histogram |
|---|---|---|---|
| `double` | 89 | 173 + 88 = **261** | 83 games × 3 hits, 6 × 2, 61 × 0 |
| `double_perm` | 76 | 152 + 74 = **226** | 74 × 3, 2 × 2, 74 × 0 |
| `pairs_add_two` | 136 | 123 + 15 = **138** | 135 × 1, **1 × 3**, 14 × 0 |
| `pairs_add_two_perm` | 128 | 119 + 11 = **130** | 127 × 1, **1 × 3**, 22 × 0 |

On `double`, 83 three-hit games are exactly `double_single_circle=83`:
two overlapping crescents plus twins on **one** printed 6-cycle (the
documented `{1,2,4,7}` + `{1,2,7,8}` + `{2,4,7,8}` geometry). Six
two-hit games are `double_multi_circle=6` (masks on different circles).
That is **simultaneous completions of several masks**, not extra wins.

Instant `pairs_add_two` seed **10355** (P2, t20, `reason=pattern`):
hits `crescent{1,2,4,7}` + `crescent{2,4,7,8}` + `twins{1,2,7,8}` on
circle 0 after `MOVE 5→2`. Same overlay, counted as one Pattern win and
three family hits. The reconstructed `double single_circle=1` on that
cell is this game, not a double-finish rule.

## Qualitative traces (decompressed `games.jsonl.gz`)

Node IDs: P1 home `{17,18,19,20}`, P2 home `{5,6,7,8}`, center `0`
(never in a mask). Opening on every cited game is the 2-2-1-1 ADD gate
onto those diamonds.

### Fortress building, home-ADD vs two-home-site

Default two-pairs **is a home-diamond game**. `pairs` 134 / 139 pattern
wins have ≥2 of the winner’s home nodes in the mask. `pairs_two` 133 /
136. `book` (which *includes* constellation) 134 / 139 — same fortress
share as plain pairs.

**`pairs` seed 300** (P1 crescent `{14,15,19,20}` circle 4, t16). Opening
ADDs 18/6, 17/7, 19/5. P1 t7 `MOVE 19→13` is the first threat the fork
classifier labels `two_geometric_gaps` (17 legal replies, all saving).
P1 later ADDs 20 and 19, SWAPs, then t16 `MOVE 17→14` with a full
diamond. Two home sites (19, 20) plus two inner/outer (14, 15). Not a
home-ADD win: the finishing action is a MOVE.

**`pairs` seed 306** (P1 home-ADD, t10). After the gate, P1 `MOVE 18→22`,
`MOVE 17→16`, then t10 `ADD to=17` completing crescent `{16,17,19,22}`.
The ADD is onto a home node; two home sites still sit in the mask. This
is the 42-count `home_ADD_wins` pattern: the last ADD is the fourth
stone of a diamond-adjacent crescent, not a distant constellation.

**`challenger` two-home = 4 / 88 pattern wins**, all the **same bridge**
`{6,7,18,19}` (seeds **302, 315, 10333** P1; **351** P2). Bridge is
“corresponding inner and outer of two opposite spokes” and happens to
eat two P1 home nodes and two P2 home nodes. Wheel and constellation
almost never sit two-home. #135’s “do not reward home fortresses” holds
in the live H2H, not just on capture-simple occupancy.

### Trades, stagnation, lockouts

Lockout rates: `challenger` 60/150 = **40%**, `challenger_perm` 67/150 =
**45%**, `double` 60/150 = **40%**, `double_perm` 72/150 = **48%**.
Pairs-family instant is 7–17%. These are not “close fights that ran
long”; many are material-empty or RECOVER loops.

**`challenger` seed 301** (P1 lockout, t13). Gate, then P1 `MOVE 19→0`,
P2 trade `MOVE 7→15`, P1 ADD 20, P2 ADD 7, P1 trade `MOVE 0→9`, P2
`RECOVER` (hole, one_reply), P1 `RECOVER`. Thirteen turns, two trades,
no pattern. Short lockout, not a slow endgame.

**`challenger` seed 10319** (P2 lockout, t148). 24 ADDs, 103 MOVEs, 13
SWAPs, 6 trades. Quiet-run mean on the cell is 18.9. This is the
stagnation the matrix was supposed to surface: wheel/bridge/constellation
do not finish, both sides shuffle.

**`double` seed 317** (P2 lockout, t18) vs **`double` seed 313** (P1
lockout, t153: 34 ADDs, 92 MOVEs, 12 SWAPs, 10 trades). Double-finish
raises the bar from one 4-set to two; when the second mask never
arrives, the game falls through to lockout / 200. `double` also has the
only turn-limit in the pairs-family block (1) and `double_perm` the only
elimination (1).

Mutual trades per cell: pairs ~1.4–2.7 enemy captures/game; challenger /
double ~5.1–5.7. Capture is happening; it is not converting to patterns.

### Offensive threats, genuine forks, defensive replies

Fork sample = first 5 seeds of each block (10 inspected). Coverage 1.0
on every cell (no `unknown`).

On crescent+twins books the first threat is almost always
`two_geometric_gaps` with many saving replies (pairs seed 300: 17/17
saving). That is a **geometric** two-way, not a legal double threat.
`legal_double_threat` is rare (pairs seed **303** t11 P1: 20 replies, 1
saving, `legal_double=true` — and P2 then wins twins `{6,8,13,14}` at
t15 by `ADD to=8`).

**Unavoidable forks** (0 saving complete replies):

| cell | seed | turn | attacker | replies | saving | notes |
|---|---|---|---|---|---|---|
| `pairs` | **10302** | 11 | P1 | 24 | 0 | After t6 P2 `MOVE 6→0` trade, P1 ADDs 20, MOVEs 20→15, ADDs 20 again. P2 t12 one-reply stall; P1 t12 `MOVE 17→14` crescent `{14,15,19,20}` |
| `pairs_add` | **10303** | 9 | P1 | 2 | 0 | Soft-must-add gate. P1 t9 `MOVE 19→15` on a full diamond; P2 bound ADD self-captures; P1 t10 `MOVE 20→13` crescent `{13,15,17,18}` |
| `pairs_add_perm` | **302** | 11 | P1 | 10 | 0 | User-cited pair, perm twin |
| `pairs_add_perm` | **10303** | 9 | P1 | 2 | 0 | Same seed as `pairs_add` 10303; still unavoidable under permute |

On `pairs` itself seed **302** is `two_geometric_gaps` (11 saving
replies), **not** unavoidable. The cited 302 / 10303 pair is
**`pairs_add_perm`**. Soft Must Add shrinks the reply set (2 legal
replies at 10303) until a geometric two-way becomes a forced loss.

Challenger forks look different: 5 `single_threat`, 2 `no_threat` in the
sample (seeds **301** and **10303** never reach a 1-away in the
inspector window). Distinct legal completions mean 1.54 vs 2.00 on
pairs. The book is not “the same two-way with different paint.”

### Overlapping prep / misdirection (challenger & double)

**`challenger` seed 300** (P2 wheel `{1,3,6,9}`, t53). Twenty-plus turns
of ADD/MOVE/RECOVER around the inner ring; t32 P2 `MOVE 3→0` is a 3-for-3
trade through the center; later SWAP 0↔21, 0↔3. The winning MOVE `23→3`
is a fourth inner node, not a home-diamond close. Pieces used for capture
are the same pieces that complete wheel. That is overlapping prep: the
center fight *is* the pattern fight.

**`challenger` seed 306** (P2 constellation `{1,6,12,18}`, t25). Every
other node of a generating circle. P2 path: 6, then 3, 18, 0, 11, 10,
12, 1, finally `ADD to=6` recycling the spawn. Constellation **does**
appear when the book is the challenger triple. It never appears on the
default book (next section).

**`double` seed 10300** (P2 single-circle double, t27). Three hits on
circle 1: crescents `{3,5,7,10}` and `{3,5,7,12}` plus twins `{3,7,10,12}`.
P1 t25 even `CLAIM`s node 7 (cap=1) trying to break; P2 `MOVE 0→3` then
`ADD to=7` restores the overlay. Misdirection: the CLAIM looks like
defense and is the hole the double refill uses.

**`double` seed 10329** (P1 multi-circle, t52). Crescent `{14,15,19,20}`
circle 4 (classic pairs fortress) **and** crescent `{18,20,22,24}`
circle 6. Two genuine circles, two home sites in each, last action `ADD
to=20`. Multi-circle is the legally harder double (6 / 89 on `double`,
2 / 76 on `double_perm`). Single-circle doubles are the overlapping
6-cycle trick, which is geometrically three masks and legally one
snapshot.

### Family dominance

| book | n | constellation | other |
|---|---|---|---|
| default `constellation,crescent,twins` (`book` + `book_perm`) | **300** | **0** | crescent 227, twins 44 |
| challenger `bridge,constellation,wheel` | 300 | 13+16 = **29** | wheel 67+60, bridge 8+6 |

Default-book constellation is dead at this search budget. The extra card
does not change how bots finish relative to `pairs` (W-D-L 101-0-49 vs
110-0-40; same 139 pattern wins on `book` vs `pairs`; same two-home 134).
`book` is `pairs` with a unused third card.

Challenger is the only cell where constellation, wheel, and bridge all
score. Wheel dominates (~75% of pattern wins). Bridge is the only
two-home family. That matches #135’s geometric story and is now visible
in actual Pattern Maker games, not just capture-simple occupancy.

Crescent still dominates every crescent+twins cell (~85–90% of hits).
Twins is the leftover, not a co-equal pair.

### Center dependence

`center_in_win=0` on all 2,400 games. Traces still **use** the center as
a hop / trade square (`pairs` 304 t11 `MOVE 19→0` then t16 `MOVE 0→9`
finishes crescent `{9,15,17,18}`; `challenger` 300 t32 3-for-3 through
0). Center is a path, not a scoring node. Occupancy at end is 0.05–0.08
on instant pairs, 0.17–0.24 on challenger. Do not read “center omitted
from masks” as “center unused.”

### Forced movement, zugzwang, Soft Must Add

`# threat zugzwang=0` on every cell (the H2H threat inspector is not
wired on these logs; `unknown` is also 0 because it was not run). Soft
Must Add **is** a forcing rule, and the JSONL shows it.

On `--must-add off` cells, `would_bind` still fires (pairs 1830, double
4140, challenger 4699). The candidate set exists; the rule does not
constrain. On `--must-add soft`, `bind == would_bind` (pairs_add 799,
pairs_add_perm 861, pairs_add_two 623).

**Why soft Must Add increased P1 advantage** (pairs 110-0-40 → 125-0-25;
pairs_two 119-0-31 → 127-0-23):

1. After the opening gate the mover almost always has a safe home ADD.
   P1 is the first to be bound (pairs_add 301 t7 `ADD to=20` bind,
   one_reply, stall).
2. Binding fills the diamond. `full_diamond_end_p2` jumps from **7
   (`pairs`) to 60 (`pairs_add`)** and 9 → 54 on the perm twin. P2 is
   stuffed onto `{5,6,7,8}` and then must MOVE; P1 keeps the extra ADD
   tempo.
3. Holes (`must_add_hole`) are real: pairs_add **301** t10 P2 `ADD to=6
   self=1` with `bind,hole` after P1’s t9 center trade opened a P2 home
   node. The hole does not free P2; it re-binds them onto the diamond.
4. Home-ADD wins **drop** (42 → 11) because the forced ADDs happen
   *early*, not as the finishing stone. Two-home wins stay ~129–134.
   Must Add accelerates fortress construction; it does not change what
   wins.
5. Early finishes jump (≤12: 38 → 65). Faster fortress = more P1
   conversions before P2 equalizes.

This is an **unfavorable** finding for Must Add as a fairness knob. It
was supposed to punch holes in fortresses; at this budget it *builds*
them, especially for P2, and P1 scores the resulting two-home crescents.

`pairs_add` **307** (the ADD_forced_wins-only lockout): P1 t7 bound
one-reply ADD 19, t9 MOVE off the diamond, t13 `MOVE 18→5` capturing
into P2’s home, t15 bound `ADD to=18`. P2 has a RECOVER at t14
(`hole,one_reply`) and then no legal reply. The bind did not Pattern-win;
it lockout-won.

### Early wins and first-player advantage (ordinary vs permute)

P1 score is high on every instant pairs-family cell and **higher** on
two-phase and Must Add. Permute twins take a few points off P1 but do
not flip the seat.

| config | base P1 | perm P1 | ≤12 base / perm |
|---|---|---|---|
| pairs | 110 | 102 | 38 / 38 |
| pairs_two | 119 | 111 | 122 / 110 |
| pairs_add | 125 | 114 | 65 / 54 |
| pairs_add_two | 127 | 122 | 120 / 118 |
| hold | 94 | 89 | 6 / 8 |
| double | 87 | 84 | 0 / 0 |
| book | 101 | 94 | 39 / 38 |
| challenger | 84 | 86 | 0 / 1 |

Two-phase is a first-player weapon. **`pairs_two` seed 300** (P1 crescent
`{14,15,19,20}`, **t9**): gate, then P1 prep `ADD 20` + main `MOVE 19→15`,
P2 skip-prep `MOVE 7→10`, P1 prep `ADD 19` + main `MOVE 17→14`. The extra
prep ADD is a free diamond stone P1 gets on the same turn as the
approach MOVE. 122 / 150 games end by turn 12. That is not a long-form
OTB game.

Challenger is the only config where perm does not hurt P1 (84 vs 86) and
block 1 is hotter than block 0 (48-1-26 vs 36-1-38). Because the two
blocks are **different seeds**, not seat swaps, that is a seed-mix
effect, not a color-swap effect. Do not claim “P2 is better on
challenger in the second half of a match.”

### Geometric vs legally achievable (single_circle vs multi_circle)

`double` logs `pattern_double_kind` from the engine. Single-circle 83 /
89 is the overlapping 6-cycle (three masks, one circle, shared nodes).
Multi-circle 6 / 89 is two disjoint crescents on different printed
circles (`10329`: circles 4 and 6).

The overlay is **legally** one snapshot: you need five occupied nodes of
the 6-cycle, not two independent four-sets. `{1,2,7}` is a geometric
fork that wins **neither** instant nor double (PR #150 fixture); the
bots in this matrix finish the five-node overlay or they lock out. Do
not teach “make two separate patterns” as the double-finish plan — that
is the rare multi-circle case. The common case is “fill one circle until
crescent and twins light up together.”

Hold’s reconstructed 3+1 “double” counts are the same overlay appearing
as extra `pattern_hits` on a hold win, not a double-finish rule.

## Honest findings (including unfavorable)

1. **Instant two-pairs is a P1 fortress rush**, not a two-pattern
   midgame. 73% P1, 96% of wins two-home, crescent ≫ twins, median 16.
2. **Two-phase makes that worse** (79% P1, median 9–10, 81% done by turn
   12). The prep ADD is an extra diamond stone.
3. **Soft Must Add makes that worse still** (83% P1 on `pairs_add`, 85%
   on `pairs_add_two`). It binds P2 onto a full diamond (`full_diamond_end_p2`
   7 → 60) and speeds P1’s two-home crescent. It is not a comeback rule
   at this budget.
4. **Default book constellation is unused** (0 / 300). `book` ≈ `pairs`.
   Do not print a third card for the default triple if this is the
   intended play.
5. **Challenger does what #135 asked** (wheel / constellation / bridge
   all score; two-home 4 / 88) **and** what we should have feared: 40–45%
   lockouts, median 43–44, P1 still ~56%, two draws from repetition /
   turn limit.
6. **Double-finish is mostly the one-circle overlay**, not two
   independent patterns. 40–48% lockouts. Interesting geometry, poor
   conversion.
7. **Hold is the only pairs-family config that looks like a game with
   answers**: 124 / 150 conversions, 26 lockouts, median 24, P1 63%.
   Pending masks are public. `hold converted=248` in the tool is a
   double-count (see table footnote).
8. **Permute does not swap seats.** It takes ~5–10 P1 wins off most
   cells. Blocks 300–374 vs 10300–10374 are different deals.
9. **Center never scores** and **is used**. Teach hops, not “ignore 0.”
10. **Search is truncated** (pairs 3,222 truncated plies; double 7,596;
    0 fallback). Light `nodes:33000` cannot see long forcing lines.
    Unavoidable-fork labels on 10 sampled seeds are complete-reply
    enumerations, not search PVs.

## Explicit limitations

- Light minimax vs minimax, `nodes:33000,iters:650`, `--jobs 4`. Not
  human play, not a solved game, not a deeper personality.
- Seed blocks are pairing-index offsets, **not** verified seat swaps.
  Block 0 vs block 1 differences are deal mix.
- `must_add present=true` on `--must-add off` cells is `would_bind`
  telemetry, not the rule firing.
- `hold converted` in `apa-kan-h2h` double-counts end + action events.
- Family totals are hits; double-finish and rare instant overlays
  over-count relative to wins.
- Forks inspect 10 seeds / cell, not 150. “Unavoidable” is
  complete-reply, not “the bot saw it.”
- Several workers recorded older `run_meta` SHAs; replay on `0764b63`
  passed. Games were not regenerated.
- Stage 1 `h2h_simplified/` is a different matrix. Do not add these 2,400
  into #127 totals.
- Nothing here is merged to `main`. Live client default remains Capture E
  until an explicit later switch.

## OTB playtesting shortlist

Filter: practical table time, **zero unnecessary persistent state /
counters / hidden info**, and a reason to exist that the H2H did not
kill.

| rank | variant | why | state to track | H2H warning |
|---|---|---|---|---|
| 1 | **`pairs`** instant two-pairs | One sentence: “two disjoint consecutive pairs on one printed circle.” Fast enough. No extra flags. | none (board occupancy) | Strong P1, fortress-heavy. Play it anyway; it is the readable game. |
| 2 | **`hold`** | Same masks, one public “this still counts after your reply.” Defense exists in the traces (seed 300: P1 threat broken, P2 later threat survives a RECOVER). | one public pending 4-set | Pending is **open**. Do not hide it. 17% lockouts, slower. |
| 3 | **`challenger` book** `bridge,constellation,wheel` | Only config that actually uses three families and drops fortress share. | three face-up cards (already public) | 40%+ lockouts, long. Stop if a playtest game hits ~40 moves with no 3-of-4. |
| — | default `book` | skip | unused constellation card | 0 / 300 constellation. It is `pairs`. |
| — | `must-add soft` | skip as a fairness fix | “must ADD if a safe home exists” (no persistent counter, but it **increased** P1) | 110→125 P1. Do not ship as the anti-fortress rule without a different budget or a hole-first wording. |
| — | `double` | optional geometry lesson, not a first playtest | “two complete 4-sets now” | 40–48% lockouts; 93% of doubles are one-circle overlays. |
| — | `pairs_two` | blitz-only | two-phase prep/main | Median 9–10, 79% P1. Fine as a teaching rush, not as the main game. |

Printable cards: [`apa-kan/game/assets/pattern_cards/sheet.svg`](../../assets/pattern_cards/sheet.svg)
(and per-family SVG/PNG in the same folder). Committed screenshots:

- [`pattern_pairs_two_way.png`](../../screenshots/pattern_pairs_two_way.png) — geometric two-way `{1,2,7}`
- [`pattern_pairs_crescent.png`](../../screenshots/pattern_pairs_crescent.png) / [`pattern_pairs_twins.png`](../../screenshots/pattern_pairs_twins.png)
- [`pattern_finish_hold.png`](../../screenshots/pattern_finish_hold.png) / [`pattern_finish_double.png`](../../screenshots/pattern_finish_double.png)
- [`pattern_book_draft.png`](../../screenshots/pattern_book_draft.png), [`pattern_book_win.png`](../../screenshots/pattern_book_win.png), [`pattern_book_sheet.png`](../../screenshots/pattern_book_sheet.png)
- [`pattern_book_dual_complete.png`](../../screenshots/pattern_book_dual_complete.png) / [`pattern_book_dual_develop.png`](../../screenshots/pattern_book_dual_develop.png) — overlapping prep

## Local play commands

From `RULES.md` and the repo README (`--bot1 human --bot2 human` for
hot-seat; default `--bot2 greedy` if omitted). Playable on this pin;
`--must-add`, `--pattern-finish`, and `--ruleset pattern-book` exist on
`0764b63`.

```bash
# 1. Instant two-pairs (shortlist #1)
cargo run --release --no-default-features -p apa-kan -- \
  --ruleset pattern-pairs --bot1 human --bot2 human

# vs exactplay minimax (use --think-ms 400+ if you want the bot to finish)
cargo run --release --no-default-features -p apa-kan -- \
  --ruleset pattern-pairs --bot1 human --bot2 minimax --think-ms 400

# 2. Hold (shortlist #2)
cargo run --release --no-default-features -p apa-kan -- \
  --ruleset pattern-pairs --pattern-finish hold --bot1 human --bot2 human

# 3. Challenger book (shortlist #3)
cargo run --release --no-default-features -p apa-kan -- \
  --ruleset pattern-book --pattern-book bridge,constellation,wheel \
  --bot1 human --bot2 human

# Optional: two-phase blitz / permute twin / Must Add (not shortlisted)
cargo run --release --no-default-features -p apa-kan -- \
  --ruleset pattern-pairs --turn-mode two-phase --bot1 human --bot2 human
cargo run --release --no-default-features -p apa-kan -- \
  --ruleset pattern-pairs --mirror-palette permute --bot1 human --bot2 human
cargo run --release --no-default-features -p apa-kan -- \
  --ruleset pattern-pairs --must-add soft --bot1 human --bot2 human

# Default book (constellation unused in H2H; included for completeness)
cargo run --release --no-default-features -p apa-kan -- \
  --ruleset pattern-book --pattern-book crescent,twins,constellation \
  --bot1 human --bot2 human

# Double-finish (geometry lesson)
cargo run --release --no-default-features -p apa-kan -- \
  --ruleset pattern-pairs --pattern-finish double --bot1 human --bot2 human
```

Hot-seat is `--bot1 human --bot2 human` (README). A plain
`cargo run --no-default-features -p apa-kan` is human vs greedy on the
**live** Capture E default, not Pattern Maker.

## Dependency / review order

Nothing in this stack is merged to `main`. Regular `--no-ff` only.
Review **this PR after #154**.

```
#132  feat(game): --channel-mode extremum                         (#125)
  └─ #140  feat(game): capture-simple combined draft caps         (#126)
#136  feat(h2h): Stage 1/3 runner + apa-kan-h2h                   (#127)
  └─ #142  feat(h2h): Stage 1 8-cell comparison                   (#127 results)
       └─ #144  feat(core): two-phase turns                       (#128)
            └─ #146  feat: --ruleset pattern-pairs                (#133)
                 ├─ #148  feat: --ruleset pattern-book            (#134)
                 ├─ #150  feat: --pattern-finish hold|double      (#137)
                 ├─ #151  feat: --must-add off|soft               (#138)
                 └─ #147  feat(h2h): Pattern Maker runner         (#139 runner)
                      └─ #154  feat(bench): integrate engine stack (#139 pin)
                           └─ **this PR**  chore(bench): 2400 results

#143  feat(pattern): #135 catalog search, frozen challenger
     (analysis only; not merged into #154. Challenger triple in
      MANIFEST.json is `bridge,constellation,wheel`.)
```

Suggested reading order for a reviewer who will not open every PR:
**#146 (what wins) → #148 / #150 / #151 (knobs) → #147 (how we measure)
→ #154 (one SHA) → this report.** `#143` if the challenger triple looks
arbitrary; it is not. `#142` if Stage 1 capture-simple context is
needed; these 2,400 games are a separate matrix.
