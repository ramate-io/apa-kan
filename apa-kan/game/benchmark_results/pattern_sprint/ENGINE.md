# What changed and what was tested

[Foundation](https://github.com/ramate-io/apa-kan/commit/0764b6396cb25146d3288c5d027a1a3cde34e5e4) → [tested changes](https://github.com/ramate-io/apa-kan/compare/0764b6396cb25146d3288c5d027a1a3cde34e5e4...727830aae1a1920ce8cadb3e282ef771594b6aa8). The review branch starts at the verified #154 head and incorporates [main](https://github.com/ramate-io/apa-kan/commit/bce6b5439a642f493615f76e0d040674cd6f7711) to retain the Bevy desk and puzzle work. Nothing was merged to main.

## Size

Run `python3 apa-kan/game/benchmark_results/pattern_sprint/loc.py 727830a` from the root. This counts nonblank, non-line-comment Rust lines in core/src and game/src, including binaries. It separates test modules and test-only helpers by filename and cfg block indentation, then matches lines within each file. This is a reproducible source measure, not a Rust parser. It counts retained live and puzzle code, including the newer client that arrived after the pin.

| Comparison | Before | Added | Removed | After | Net |
|---|---:|---:|---:|---:|---:|
| Production vs #154 | 38,059 | 9,018 | 12,017 | 35,060 | −2,999 |
| Test vs #154 | 23,987 | 2,424 | 7,250 | 19,161 | −4,826 |
| Production vs main | 36,861 | 3,752 | 5,553 | 35,060 | −1,801 |
| Test vs main | 20,579 | 1,632 | 3,050 | 19,161 | −1,418 |

Outside that count, the only other Rust change against the pin is a one-line smoke harness replacement from main. The frozen benchmark directory adds 477 lines of runner, summary, test and accounting Python plus its README. Later analysis, tables, recordings and archives are separate. No generated art counts toward savings. Existing pattern card assets and screenshots inherited from #154 illustrate historical rules, including retired families. Use the [current rules](../../../../docs/pattern-maker.md) for these two books.

## Scope and behavior

- `RuleSet::pattern_maker` selects a public book and capture rule. Control and its cascade, ratchet, token fields and opening remain for the unchanged live default. Solo uses shared traversal and puzzle adjudication. Compatibility fields are inert for Pattern Maker. The old capture-score lobby option and experimental combinations are gone. No extraction, Extinction, Clean Capture, two-phase, Must Add, instant or double finish, random book, IndependentMax or score tiebreak is selectable here.
- Core owns contacts, support, travel, legal actions, casualties, FIFO and turn priority. Core and Bevy use the same resolved contacts. Movement counts distinct neighbors. The center can contribute twice to scoring. P1 and P2 each have 64 Classic masks or 55 Developed masks after home filtering. A pending Hold contains every qualifying mask. Only an identical survivor wins.
- The shared search evaluates the best eligible missing-site distance on each side, with one capped bonus for multiple distinct one-site targets. Ordering considers legal landings, relevant missing sites and pending masks. Geometric pressure and supported-neighbor mobility are estimates. The engine resolves actual actions including remote breaks. Pending replies are searched without a quiet stand-pat shortcut. Clone and discard restores the parent. The tactical suite compares successors and checks distinct futures for the same visible board. Exhaustive shared-core witnesses are calculated offline.
- Version 2 recordings reject old experiment settings. For historic data use the engine at each original PR head. The new rules payload also affects hosted records. Before deployment, migrate or version stored matches and coordinate client/server upgrades. Keep the live service on its existing build.

## Verification

Rust 1.95.0 with Cargo.lock. From the repository root, the principal checks were

```sh
cargo fmt --all -- --check
cargo check --locked --workspace --all-targets
cargo build --locked -p apa-kan --bin apa-kan
cargo build --locked --release --no-default-features -p apa-kan --bin apa-kan-bench --bin apa-kan-h2h --bin apa-kan-analyze
cargo test --locked --release --no-default-features -p apa-kan-core -p apa-kan --lib
cargo test --locked -p apa-kan-view --lib
cargo test --locked -p apa-kan-server --test e2e_games -- --test-threads=1
(cd apa-kan/game/benchmark_results/pattern_sprint && python3 -B -m unittest -v test_summarize)
```

- 545 core, 132 headless game and 6 view tests passed. Two summary tests cover rejection and accounting. A replay round-trip failure exposed noncanonical unused P2 color slots under permutation. Fixing those slots and directing the replay fixture toward a legal Hold preceded the frozen run. Both palettes and all six configurations passed. The paired exactplay test uses seed 80300 and the full work budget to find the sole saving SWAP in all six. Fixtures cover contact ties, exact braid, bead and zag signs, geometry, home exclusion, pending state restoration, pressure from overlapping claims, off-site breaks, returns, strict ADD, lockout, repetition and terminal priorities.
- The integrated desktop library passed 150 tests before the final mirrored-padding fix. All 146 non-writer tests passed again at the frozen source. The automated local-play test drives the human controls for both seating modes through draft and eight plies, with a reduced test-only bot budget. In a Linux Xvfb window, scripted mouse input completed both human secret picks, reveal, both public reserves and two opening placements in II-C. The other player's seven were hidden during the second secret pick. The six families were visible in draft and play. [Human seats](human.png) show turn 3. At the frozen source a second scripted window completed the human versus minimax draft, all six opening placements, a MOVE to center and the bot reply, reaching [turn 9](bot.png). These were input checks on a virtual display with software Vulkan, without an audio device. See [timing and budget](SMOKE.md) for release coverage.
- The workspace check includes the server and shared consumers. Puzzle logic ran in unit tests. Three local server game tests passed including restart persistence, signed create/join/move/resign and registered key indirection. Hosted Pattern Maker, deployments, real multiplayer, browser and mobile targets and full interactive puzzle sessions were not exercised. The earlier Stage 1 command transcripts contain trailing spaces. They are preserved verbatim. The diff from the foundation passes whitespace checks.
