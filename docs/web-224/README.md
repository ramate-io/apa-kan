# Ododo web · #224 release record

**Go for candidate integration. Hold production.** The verified source is [a1011ca](https://github.com/ramate-io/apa-kan/commit/a1011ca92326b8f42dd49fd5415a876273916fe6) on [#228](https://github.com/ramate-io/apa-kan/pull/228). This candidate uses **projection 5 and bench reader 3**. The projection 4 records in [the earlier report](history-v4.md) document historical tests only. Never use a v4 build to recover a ledger containing a v5 challenge.

| Milestone | Immutable source |
| --- | --- |
| Main with [#221](https://github.com/ramate-io/apa-kan/pull/221) and Access | `bb84b35f1ae14c2628a76ede0ad8db605c850fad` |
| [#222](https://github.com/ramate-io/apa-kan/pull/222) reviewed and merged | `b8451f327cce344e42e70e74cc385c16e88d23b4` and `c9f66c35e0cf82cc310e37ed36d1a5d4efff0a8c` have identical trees |
| Shop and Developed migration [#239](https://github.com/ramate-io/apa-kan/pull/239) | `6a194715e8b18b478996bf633cfbda784f106567` |
| Main after owned tiles [#240](https://github.com/ramate-io/apa-kan/pull/240) and puzzle lessons [#246](https://github.com/ramate-io/apa-kan/pull/246) | `e1eb2de7d64a9666214307cb3dd6cffdb7510939` |
| [One-file correction](https://github.com/ramate-io/apa-kan/compare/e1eb2de7d64a9666214307cb3dd6cffdb7510939...a1011ca92326b8f42dd49fd5415a876273916fe6) | `a1011ca92326b8f42dd49fd5415a876273916fe6` · tree `2e7419b43e73c6c80a333b539ef43ffbab9c0c80` |

## Acceptance on 0.4.0

All 11 applicable PR checks passed, with five skipped. The [release tests](https://github.com/ramate-io/apa-kan/actions/runs/51761210660) had 841 passes, zero failures and three ignored. [Web CI](https://github.com/ramate-io/apa-kan/actions/runs/51761215181) passed the optimized build, disposable account acceptance and hosted Chromium smoke with all tutorial profiles. Download the [CI web bundle](https://github.com/ramate-io/apa-kan/actions/runs/51761215181/artifacts/17839391256) or the [smoke gallery](https://github.com/ramate-io/apa-kan/actions/runs/51761215181/artifacts/17839677473). CI bundle archive SHA-256 is `832b8f0e9d48322b54e0ae4e61ade3cf5926a65d7572bd524736ffa08e2bc6ee`.

The separate loopback build used wasm-bindgen 0.2.129 and Binaryen 133 with -Oz. Its WASM was 48,551,130 bytes, 16,239,822 gzipped, SHA-256 `7ea9f8b8b5a859f466d93bf38a7ae74a997f4036ae961626a21e0a71a50d5888`. Disposable [health](healthv5224.json) matched the manifest for rules 3, projection 5, bench draft 3, admin and API 1, epoch 0 and apa-kan/tx/v1.

All 27 price discs showed text contrast in each of six frames. The selected +3 tile displays a cost of 3/17. [Fresh phone](frames/v5/draft.png) · [selection](frames/v5/selected.png) · [320×640](frames/v5/selected-320-640.png) · [390×844](frames/v5/selected-390-844.png) · [390×930](frames/v5/selected-390-930.png) · [1280×800](frames/v5/selected-1280-800.png).

In a private challenge using signed `game.create_owned_v1` and `game.join_owned_v1`, P1 established Long Crescent on sites 0, 12, 14, 15 and 21 on action 19. P2 reloaded at signed sequence 30. The identical head and exact pending mask survived. P2's ADD on site 6 left the pattern intact. P1 won by Hold on action 20, sequence 31. [Route, masks, FIFO lengths and signed heads](owned.json).

| Moment | Desktop | Phone |
| --- | --- | --- |
| Pending | [P2](frames/v5/before-reload-desktop.png) | [P2](frames/v5/before-reload-phone.png) |
| Reconnected | [P2](frames/v5/reconnected-desktop.png) | [P2](frames/v5/reconnected-phone.png) |
| Result | [Desktop](frames/v5/result-desktop.png) · [other seat](frames/v5/result-other.png) | [P1](frames/v5/result-phone.png) |

At each action the two browser contexts retrieved identical server projections. Both sockets received the signed head. The UI exposed the expected actor during play, status and exact pending masks. Each signed prefix replayed successfully. Two independent production Session reconstructions checked board and queue against the transaction fold across 31 commits, 20 previews and two snapshot restores. Full board and FIFO comparisons used Session state. The browser probes did not read internal board memory. The queue stayed empty in this game. The historical checks below include nonempty queues.

These are automated Chromium checks with disposable accounts, scripted play and a software renderer. The watchdog reported 69 frame-loop wakes during the extended run. These results establish functional behavior only. Physical device performance, human usability, purchases with real funds and production recovery remain unverified.


## What ships

- #222 added skippable tutorials, return through Help, launch menus and personal starter decks. It removed the Classic and auto-deal lobby paths. The [earlier controls](history-v4.md#rules-and-setup) cover six families, 55 masks per side, own-home exclusion, the exact one-reply Hold, opening, movement support, two-action return bans, local simultaneous removals and survivor-only neutral surrounds. The [additional fixture](checks/hold224.rs) checks how replacement and loss of a neighbor change Hold after SWAP.
- #228 keeps cost text inside the background disc. A fresh phone start originally hid prices while updating the total correctly. [Original comparison](history-v4.md#phone-first-correction) · [personal and guest reloads](history-v4.md#corrected-build-with-the-account-service-unavailable) · [desktop and mobile tutorials, draft, bot, puzzles and Help](history-v4.md#browser-acceptance).
- #240 changed new hosted creation. The latest browser uses signed owned creation and join, including with no replacements. Matches still draft 7 + 4 from 27, cost ≤17 with emblems, ≤5 physical rings per color and ≤6 of each special. Our private challenge used fresh test accounts with unchanged starters. Replacement admission, purchases and recovery delivery are separate from this starter-only acceptance route.
- #246 extended Developed contact handling to solo boards. H2H still uses Developed C. The [research draft](https://github.com/ramate-io/apa-kan/pull/227) stays pinned to #222's original starter distribution. Neither it nor [#223](https://github.com/ramate-io/apa-kan/pull/223) belongs in the release.

## Replay and reader compatibility

The v5 client and transaction code replayed **198 historical commits** from five disposable games. Session checks compared exact tiles and ownership, benches, FIFO order, legal actions, masks and outcome with the signed fold. All 105 v3 prefix projections also matched the original #221 outputs byte for byte. Server and reconnect tests cover stale heads, invalid reveals, account changes and signed replacement integrity. Earlier games retain their signed setup and never consult today's receipts to reinterpret a historical deal.

| Version and stream | Commits | Incoming previews | Pending restores | Maximum FIFO |
| --- | ---: | ---: | ---: | ---: |
| v3 signed draft | 40 | 29 | 0 | 2 |
| v3 automatic | 65 | 62 | 2 | 2 |
| v4 Wheel | 32 | 21 | 2 | 0 |
| v4 Fan | 29 | 18 | 2 | 0 |
| v4 Twins | 32 | 21 | 2 | 1 |

## Rollout gate

All 21 local rollout, Developed transition and payment policy tests passed. The [current selection gate](https://github.com/ramate-io/apa-kan/blob/a1011ca92326b8f42dd49fd5415a876273916fe6/deploy/gcp/rollout.py) rejects an ordinary or partial transition. Use the [current operator procedure](https://github.com/ramate-io/apa-kan/blob/a1011ca92326b8f42dd49fd5415a876273916fe6/deploy/gcp/SHOP.md#developed-migration) and [hosted guidance](https://github.com/ramate-io/apa-kan/blob/a1011ca92326b8f42dd49fd5415a876273916fe6/apa-kan/net/README.md#deployment-and-rollback).

1. Verify actual account state, Access owner, origin, chain, operator, backups, release history and recovery digest. Rehearse on a disposable copy, including old signed game replay and migration 005. Validate canonical-origin passkey enrollment and private mail delivery in the approved environment before promotion.
2. After integration, verify the exact main tree. The first Access v1 or starter-only Developed transition to owned play requires explicit staging with all services at one reviewed main SHA and the Developed cutover option. Keep new writes closed. Run the account, recovery and game audits. Upgrade the API, all readers, admin and clients in order. Drain stale clients. Compare health with the target manifest, confirm admission checks and play through a reconnect before opening writes.
3. Stop on identity or reader drift, replay or head divergence, stale mutation, failed draft, recovery or reconnect. Freeze writes and preserve the ledger. Retry interrupted rollout on the same commit and images. Once new writes are possible repair forward with a compatible reader. Retain owned history, Shop orders and additive tables. Reconcile payment obligations before any compatible recovery. The integrated base e1eb2de has matching readers. No live recovery image or history ID was certified. A shared reader defect would require a forward fix.
4. This review made no deployment or live account, order, inventory or ledger changes. Production requires separate operator review.

## Reproduction

Copy this `docs/web-224` directory into a clean checkout of `a1011ca92326b8f42dd49fd5415a876273916fe6`. The evidence checkout itself predates v5. Use loopback URLs, disposable data and the locked dependencies with Binaryen 133 and wasm-bindgen 0.2.129. These standalone checks do not alter the served game.

```sh
set -eu
ev=docs/web-224/checks
mkdir -p apa-kan/core/tests apa-kan/tx/examples apa-kan/net/examples
cp "$ev/hold224.rs" apa-kan/core/tests/
cp "$ev/accept5.rs" apa-kan/tx/examples/accept224.rs
cp "$ev/sessions224.rs" apa-kan/net/examples/
cargo test --release --locked --no-default-features -p apa-kan-core -p apa-kan --lib -- --test-threads=2
cargo test --release --locked -p apa-kan-core --test hold224
(cd deploy/gcp && python3 -m unittest test_rollout test_developed test_payments)
cargo build --locked -p apa-kan-server
cargo build --release --locked -p apa-kan-tx --example accept224
npm ci --prefix packaging/web/smoke
(cd packaging/web/smoke && npx playwright install chromium)
export APAKAN_API_URL=http://127.0.0.1:34173 APAKAN_PUBLIC_URL=http://127.0.0.1:8083
export WASM_OPT="$(command -v wasm-opt)"
OUT=dist/optimized bash packaging/scripts/build-web.sh
d=$(mktemp -d)
export PORT=34173 APA_KAN_DATABASE_URL="$d/test.db" APAKAN_LEDGER_URL="sqlite:$d/test.db"
export APAKAN_OPERATOR_SEED_FILE="$d/operator.seed" APAKAN_CORS_ORIGINS="$APAKAN_PUBLIC_URL,$APAKAN_API_URL"
target=${CARGO_TARGET_DIR:-target}
"$target/debug/apa-kan-server" >"$d/server.log" 2>&1 & server=$!
python3 -m http.server 8083 --bind 127.0.0.1 --directory dist/optimized >"$d/web.log" 2>&1 & web=$!
trap 'kill "$server" "$web" 2>/dev/null || true' EXIT
curl --retry 20 --retry-connrefused -fsS "$APAKAN_API_URL/health"
export SMOKE_URL="$APAKAN_PUBLIC_URL" ACCEPT224="$target/release/examples/accept224"
driver=packaging/web/smoke
SMOKE_HOLD=1 SMOKE_TUTORIAL=all SMOKE_OUT="$d/local" node "$driver/smoke.mjs"
patch -s -o - "$driver/smoke.mjs" "$ev/hold5.patch" > "$driver/check224.mjs"
SMOKE_ONLY_HOSTED=1 SMOKE_HOSTED=1 SMOKE_OUT="$d/signed" node "$driver/check224.mjs"
```

The extended driver writes the disposable host stream and projection to a fresh `/tmp/check-224-*` directory. Run `cargo run --locked -p apa-kan-net --example sessions224 -- /path/to/stream` on that stream. New accounts change the decks and legal line. The bounded route search can fail on a different deal. For a historical game, [historycheck224.rs](checks/historycheck224.rs) accepts a JSON object containing the signed transaction array `txs` and terminal `head`. Run it as a tx example on the two revisions and compare stdout with `cmp`.

To reproduce the price regression, run the following while the local services above are running. Use a fresh output directory per revision, the same Playwright dependencies and Python with Pillow installed. Compare the selected cost against the displayed total. The check exits nonzero if it detects missing text.

```sh
sed '/^let code = 0;/,$d' "$driver/smoke.mjs" > "$driver/badges224.mjs"
cat "$ev/badges.mjs" >> "$driver/badges224.mjs"
SMOKE_OUT="$d/badges" node "$driver/badges224.mjs"
python3 "$ev/badges.py" "$d/badges"
```
