# Pattern Maker comparison

[Recommendation and fresh results](RESULTS.md) · [Comparison tables](TABLES.md) · [Screening decision](SCREEN.md) · [Trace review](TRACES.md) · [Build and compatibility](ENGINE.md)

Run from the repository root at the frozen engine revision. Schema v2 records variable-size site sets, both the requested book and its geometry fingerprint, and the full draft. Use each archived recording’s original engine for older formats. The pre-consolidation Pattern Maker runner was at `0764b6396cb25146d3288c5d027a1a3cde34e5e4`. The old experiment scripts and recordings stay in their original directories.

```sh
cargo build --locked --release --no-default-features -p apa-kan --bin apa-kan-bench --bin apa-kan-h2h
tools=apa-kan/game/benchmark_results/pattern_sprint
bins=${CARGO_TARGET_DIR:-target}/release
out=results
jobs=4
python3 "$tools/run.py" --bin-dir "$bins" --out "$out" --jobs "$jobs" --stage smoke
python3 "$tools/run.py" --bin-dir "$bins" --out "$out" --jobs "$jobs" --stage screen --games 40
python3 "$tools/summarize.py" "$out/screen" --json screen.json >screen.md
```

Record the screen decision and timestamp before running the next commands. This run used `finalists=I-C,II-C`.

```sh
finalists=I-C,II-C
python3 "$tools/run.py" --bin-dir "$bins" --out "$out" --jobs "$jobs" --stage confirm --cells "$finalists" --games 60
python3 "$tools/summarize.py" "$out/screen" "$out/confirm" --json comparison.json >comparison.md
```

The worker count is global across games and includes validation. Each job plays one game using its own process, then validates it. Smoke uses 80300. Screen and confirmation start at 50300 and 60300. Set `--games` to a common shorter prefix for a reduced run. Repeat with a larger prefix to resume. Always use the same frozen binaries and revision for a given output tree. Supply `--engine-sha` if HEAD has moved since building. The runner records the declared revision, binary hashes, command lines, timings, CPU details and each game’s checksums. Rerun an invocation with `--replay-only` to independently replay all its retained logs and compare traces and metrics, including when binaries were rebuilt at the recorded revision. The validator regenerates the collections and search picks, replays legal actions and checks the resulting log, including the surviving masks. Node counts and depth are observations of the original search. Replaying does not repeat that search.

For one recording use its cell’s book, capture rule, palette and exact seed.

```sh
"$bins/apa-kan-h2h" validate --book classic --capture additive --palette standard --seed 50300 \
  --log "$out/screen/I-A/standard/50300.jsonl.gz" --trace trace.jsonl
```

## Reading the summaries

- The summary uses the longest complete prefix across all games and palettes in each stage. Its `--games` and `--fresh-games` options constrain the first and second stages. It checks recording and trace hashes, expected IDs and paired collection fingerprints. Palettes are diagnostic variants. A common seed does not make them a verified seat swap.
- W-D-L is from P1’s perspective. Wilson 95% intervals use decisive games and are descriptive. Shared seeds can induce dependence between palettes. P90 uses nearest rank. Peak/out gives separate medians of game maxima for all occupied sites and sites outside their current owner’s home. JSON `by_turn` includes only games reaching the given completed turn and includes the position immediately following that turn, even if terminal.
- One claiming turn opens one Hold. Only a completed reply counts as answered. A turn that arms a formation then ends in lockout, repetition or cap has no reply. Any surviving announced mask yields one conversion. A family is represented if it has at least two sole-family wins and at least 5% of all sole-family wins in that group. Multi-family wins and individual hits are separate counts.
- MOVE availability is the fraction of turns with at least one legal MOVE among starts without a compulsory opening ADD. Lockout counts report ADD obstacles by game and classify each stranded tile by its first applicable MOVE obstacle, in order of insufficient support, no geometric path, then remaining restrictions. These counts do not attribute a unique cause to a game.
- A shared core is an owned triple in eligible masks from multiple families at the active player’s turn start. A verified core has two distinct legal actions that arm different families containing that triple with a reply available. This checks the immediate continuation only. Trace files record the starting legal choices, witnesses and defense count, then the chosen action’s consequences. Each `after` triple is site, owner, tile ID. The longest removal-free run can include progress via moves or flips. Review such sequences before drawing conclusions about stagnation.
- Depth includes zero-depth decisions. Truncation counts actions reaching the 33,000 node budget. The shared search protocol uses exactplay minimax for both seats, search picks, mixed same-deck collections, SUM zags, 650 iterations in the work limit and no depth probe.

## Recheck archived games

Keep the analysis scripts from the integration branch and build the two release binaries from the engine commit in [SMOKE.md](SMOKE.md). From this directory, check the hashes with `sha256sum -c SHA256SUMS`. From the repository root, set `tools`, `bins` and `out` as above and extract the desired stages into an empty output directory. For example, for the screen use the following commands.

```sh
mkdir -p "$out"
tar -xzf "$tools/screen.tar.gz" -C "$out"
python3 "$tools/run.py" --bin-dir "$bins" --out "$out" --jobs 4 --stage screen \
  --engine-sha 727830aae1a1920ce8cadb3e282ef771594b6aa8 --replay-only
python3 "$tools/review.py" "$out/screen" >review.jsonl
```

Each archive retains the invocation history, manifests and the complete triplet per game under `stage/cell/palette/seed`. The runner validated files in a staging directory before moving them to the published locations, so the commands in the metadata show the original temporary paths. Reusing a prefix validates it again and adds only missing games.

`review.py` emits turn numbers starting at one. It flags shared cores with verified alternatives, replies with exactly one defense, replies facing multiple masks and breaks that arm an immediate counterclaim. For each broken Hold, it checks the claimant’s next four turns for an answered claim in a different family sharing at least two sites. Among candidates it favors survival, then larger overlaps. These are opportunities observed in play, not proof of intent. A quiet run consists of MOVE or SWAP actions without removals, flips, announcements or answers. The trade window counts turns with a removal in the busiest twelve consecutive actions, regardless of owner or destination. A stranded turn has an unsupported piece and no legal MOVE outside a compulsory opening placement. Other actions may still be legal.

To reproduce the published analysis with the final scripts, use the checkout containing this report. The engine commit has the same Rust sources. Extract all three stage archives, then run

```sh
python3 "$tools/summarize.py" "$out/screen" "$out/confirm" --json comparison.json >comparison.md
python3 "$tools/review.py" "$out/screen" "$out/confirm" >review.jsonl
```
