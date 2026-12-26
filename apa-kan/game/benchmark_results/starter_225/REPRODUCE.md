# Run and audit the matched study

Use a clean Linux checkout with Rust 1.95.0, Cargo.lock, Python 3.10+ and the workspace build prerequisites. Everything below is offline game research. Never ship this branch.

## Inputs and exposure

- [Plan and fixed seeds](PLAN.md) committed at `08c29a0`. The control tree is [b8451f3](https://github.com/ramate-io/apa-kan/commit/b8451f327cce344e42e70e74cc385c16e88d23b4), identical to the #222 merge tree. #228 changes only the display of prices. The later Shop integration did not change the core, game transaction or view sources. The study stays pinned.
- [Frozen runner](https://github.com/ramate-io/apa-kan/commit/6d0a67838bbaa2c43333dbe446c7004576960e3d) · [protocol with source, binary and seed digests](archive/protocol.json) · [run times](archive/runs.jsonl) · [seed manifest](seeds.json) · [checksums](SHA256SUMS).
- [Setup adapter](../../src/bin/starter225/setup.rs) starts with two synthetic, independent personal starters and a second independent stream per account. It appends a second 27 rather than asking the capped production generator for 54. It requires unique IDs, validates both pick stages and checks invariant face metadata. The packer checks reversal and first-half identity. Each secret seven and revealed extension to eleven follows the original cost cap of 17 including emblems, five physical rings per color and six each of bead, braid and zag. Static picks preserve the natural ordered IDs. The asymmetric treatment changes A on even pairs and B on odd pairs.
- [Shared resolution](../../../core/src/game/study.rs) uses a private cell selector on the research branch. No variant enters hosted creation or the production rules wire format. The [runner](../../src/bin/starter225/main.rs) starts fresh searchers per game. Both seats use exactplay minimax, 33,000 nodes and 650 iterations, without a probe. Minimax records nodes and depth. Its iteration counter is zero. The draft policy uses the iteration allowance for rollout samples, and its existing refinement cap is 256 substitution attempts per picker call. No additional search was granted to the larger pools.
- Each game header in a pair file has a `record` containing spec, cell, game log and setup, plus the `static` diagnostic. It is followed by one audit JSON object per action. Use [stream.py](stream.py) to read the blocks. Each decision counts all legal alternatives by kind and effect. Selected actions retain tile IDs, effects, witnesses and resulting board and FIFO. Legal lists are regenerated on demand. The hashes include legal order and raw audit lines. Game and seat level exports are [games.jsonl.gz](results/games.jsonl.gz) and [seats.csv](results/seats.csv).
- [Records](archive/score/records.jsonl) fingerprint each game and the ordered setup. [Draft effort](archive/score/effort.jsonl) records actual pools, search and diagnostics. [Timing](archive/score/timing.jsonl) covers the first draft generation and search play separately. It excludes verification and packing. The run summary includes all elapsed time. The [pilot](archive/pilot) contains four natural 27 C games matched to the independent baseline, twelve variants and four larger games. Its transformed drafts were regenerated without scoring.

## Validate the published files

From the repository root on the research draft, use one global worker budget. These commands run sequentially. The archive verifier reconstructs the original bytes and regenerates states, terminal outcomes, legal actions, decision rows, static diagnostics and all fingerprints. `--redraft` also runs search drafting and checks the effort log. Replay does not rerun minimax. Search counters are recorded observations subject to budget and fingerprint checks. Rebuilding in a different path or toolchain can change the executable digest. The verifier reports binary equality separately.

```sh
set -eu
study=apa-kan/game/benchmark_results/starter_225
cargo fmt --all -- --check
cargo build --release --locked --no-default-features -p apa-kan --bin starter225
runner=$(realpath "${CARGO_TARGET_DIR:-target}/release/starter225")
cargo test --release --locked -p apa-kan-core --lib
cargo test --release --locked -p apa-kan-core --test hold224
cd "$study"
sha256sum -c SHA256SUMS
python3 -B manifest.py | cmp seeds.json -
python3 -B verify.py archive/pilot --binary "$runner" --jobs 4 --redraft
python3 -B verify.py archive/score --binary "$runner" --jobs 4 --redraft
python3 -B -m unittest -v test_analyze
recheck=$(mktemp -d)
python3 -B analyze.py archive/score "$recheck"
for f in "$recheck"/*; do cmp "$f" "results/$(basename "$f")"; done
python3 -B supplement.py | cmp results/supplement.txt -
python3 -B trace.py archive/score 09-BA-27-natural-C 5 --legal-binary "$runner"
```

Compression headers or compressed bytes may vary across Python or zlib releases. Compare decompressed records in that case. The pilot also exercises rejection of seven corruptions affecting pair, treatment, budget, counters, move, length and picks.

## Rerun search or resume

From the repository root, check out the exact frozen runner in a separate worktree. Keep the same binary, protocol, checkout, platform and output directory when resuming. For an independent repeat start with a new directory. The example uses four logical workers. The default example assumes the same Linux cgroup files as the archived run. Change the budget in both commands together for a smaller machine.

```sh
set -eu
base=$(mktemp -d)
study=apa-kan/game/benchmark_results/starter_225
git worktree add --detach "$base/engine" 6d0a67838bbaa2c43333dbe446c7004576960e3d
cd "$base/engine"
cargo build --release --locked --no-default-features -p apa-kan --bin starter225
runner=$(realpath "${CARGO_TARGET_DIR:-target}/release/starter225")
out="$base/run"
python3 -B "$study/run.py" pilot --binary "$runner" --out "$out" --jobs 4
python3 -B "$study/run.py" score --binary "$runner" --out "$out" --jobs 4
```

A protocol-bound pilot receipt gates scoring. Individual outputs are atomic. The same invocation regenerates and checks existing drafts and replays saved games, running search only for missing recordings. A mismatching output fails. Inspect any `failures.jsonl` before retrying and preserve it. Never change seeds, treatments or budgets to bypass a failure.

The host quota was four CPUs and 16 GiB. The two-worker pilot took 587.434 s (122.6 games per hour including 48 drafts). The actual scored session used [reserve.py](reserve.py) to hold two of the four slots until local browser acceptance completed. This wrapper only affects scheduling. Its invocation from the frozen worktree was `python3 -B /path/to/reserve.py "$study" "$runner" "$out" /path/to/ready` in place of the score command. The ready file was created after browser testing. All four workers became active at 06:17:27 UTC. The full scored run took 12,758.333 s (3 h 32 min 38 s), including verification and packing. It retained all slow games, including the 200-action caps. No game failed, was replaced or needed a repair.

## Independent production baseline

[control.rs](control.rs) is a standalone example compiled on the original #222 tree. It runs the production starter, picker, exactplay and replay, emitting ordered legal lists on stderr. The four references are independent checks of the pilot controls. They add no scored games. From the research repository root, after finishing any other jobs, run the following with a fresh directory.

```sh
set -eu
root=$PWD
study=apa-kan/game/benchmark_results/starter_225
temp=$(mktemp -d)
git worktree add --detach "$temp/control" b8451f327cce344e42e70e74cc385c16e88d23b4
mkdir -p "$temp/control/apa-kan/game/examples"
cp "$study/control.rs" "$temp/control/apa-kan/game/examples/control225.rs"
cd "$temp/control"
cargo build --release --locked --no-default-features -p apa-kan --example control225
control=$(realpath "${CARGO_TARGET_DIR:-target}/release/examples/control225")
cd "$root/$study"
python3 -B - "$control" "$temp" <<'PY'
import json, os, subprocess, sys
from pathlib import Path
import run
for i in (0, 1):
    for order in ("AB", "BA"):
        s = run.spec(i, order, 27, "natural")
        name = str(i) + order
        out = Path(sys.argv[2]) / (name + ".jsonl")
        p = subprocess.run([sys.argv[1], "--seed", str(s["play"]), "--games-log", out],
                           env=dict(os.environ, PAIR=json.dumps(s["seeds"])),
                           capture_output=True, check=True)
        assert p.stderr == Path("references", name + ".legal").read_bytes()
        assert json.loads(out.read_bytes()) == json.loads(Path("references", name + ".jsonl").read_bytes())
PY
```

All four original controls matched the unmodified game logs and legal lists over 344 decisions. The release build passed 489 core unit tests and two exact-site SWAP integration fixtures. The analysis has ten synthetic tests. The draft counters recorded 139,214 rollout calls at 27 and 256,850 at 54, 650 samples each. All 960 scored drafts had zero pick failures, collection resamples, collection repairs and extension repairs. Cap skips are reported in [the supplement](results/supplement.txt). Preflight fixed a diagnostics reset and a fixture that originally checked the displaced partner instead of the replacement. Both fixes preceded the frozen pilot and scoring.
