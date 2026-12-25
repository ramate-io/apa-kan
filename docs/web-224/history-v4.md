> Historical evidence only. Projection 5 supersedes these release and rollback notes. See the [current candidate](README.md).

# Ododo web release decision · #224

**Go for the web candidate at [e41ece9](https://github.com/ramate-io/apa-kan/commit/e41ece938207f2f2c226ab4783cabb988fc41710). Hold live rollout.** Integrate the phone-first price fix in [#228](https://github.com/ramate-io/apa-kan/pull/228) before packaging for players. [#222](https://github.com/ramate-io/apa-kan/pull/222) includes the tutorials, menus and saved starters. The first starter write requires every ledger reader to support projection 4. An operator still needs to verify the migration, recovery digest and release history. No deployment or live data access was part of this check.

## Final integration on the 0.3.0 shell

[Shop and the Developed migration](https://github.com/ramate-io/apa-kan/pull/239) landed during the study. #228 was updated to include that main revision. The [diff from 6a19471](https://github.com/ramate-io/apa-kan/compare/6a194715e8b18b478996bf633cfbda784f106567...e41ece938207f2f2c226ab4783cabb988fc41710) remains one UI file. The core, view, transaction and client session sources are identical to the #222 build. The benchmark base is fixed.

| Source | Revision |
| --- | --- |
| Integrated main | `6a194715e8b18b478996bf633cfbda784f106567` |
| Corrected candidate | `e41ece938207f2f2c226ab4783cabb988fc41710` |
| Candidate tree | `1e686d807fbae3a4d4335a98e7d91cf98d2f49fa` |

All 11 active checks passed. [Workspace release](https://github.com/ramate-io/apa-kan/actions/runs/51753052991) logged 831 passed, zero failed and two ignored. [Optimized web, account and browser tests](https://github.com/ramate-io/apa-kan/actions/runs/51753057786) passed. [0.3.0 web archive](https://github.com/ramate-io/apa-kan/actions/runs/51753057786/artifacts/17835392352) · [CI captures](https://github.com/ramate-io/apa-kan/actions/runs/51753057786/artifacts/17836002554). Archive SHA-256 `536fbfb44608b990055d6cba7e908448b3b8cd8f0105c2185919c5961491f4cd`.

[Health](healthlatest224.json) matched the [candidate manifest](https://github.com/ramate-io/apa-kan/blob/e41ece938207f2f2c226ab4783cabb988fc41710/deploy/gcp/compatibility.json). The local optimized game WASM was 48,501,318 bytes, 16,225,728 gzipped, SHA-256 `1b3f94631e8207e392335ff7bd91c05ac40a19ee0107c1fa559310f885cc65f6`. The tests ran on a disposable SQLite host and Chromium with software rendering. The watchdog woke the loop 186 times under concurrent load. These checks validate behavior and layout only.

All 27 badge interiors had text contrast in all [six price captures](frames/current). The selected tile displayed −3 with a total of 3/17. Two fresh browser contexts completed the signed starter draft. At action 20 P2 held Twins on 3, 18, 22, 24. P1 reloaded at sequence 31 with the identical head, masks and one queued tile. P1's ADD at 19 left those sites intact. P2 won at sequence 32. [Recorded route and checkpoints](current.json). Both client reconstructions matched replay for 32 commits, 21 previews and two pending restores. This check reused the original replay helpers with unchanged core, transaction, view and session sources.

| Check | Desktop | Phone |
| --- | --- | --- |
| Individual costs | [1280 × 800](frames/current/selected-1280-800.png) | [390 × 844](frames/current/selected.png) · [320 × 640](frames/current/selected-320-640.png) |
| Pending Twins | [P1](frames/current/before-reload-desktop.png) | [P1](frames/current/before-reload-phone.png) |
| Restored | [Reconnected](frames/current/reconnected-desktop.png) | [Reconnected](frames/current/reconnected-phone.png) |
| Reply and result | [P1](frames/current/result-desktop.png) · [P2](frames/current/result-other.png) | [P2 win](frames/current/result-phone.png) |

## Cutover for the current build

The [Developed procedure](https://github.com/ramate-io/apa-kan/blob/e41ece938207f2f2c226ab4783cabb988fc41710/deploy/gcp/SHOP.md#developed-migration) supersedes the original rollout notes below. All 20 local policy tests passed with `cd deploy/gcp && python3 -m unittest test_rollout test_developed test_payments`. Neither the live migration nor Checkout was exercised here.

1. Confirm the actual source environment, owner, operator, chain, release history, backups and identities. Rehearse on a disposable copy, resolve account exceptions and establish a compatible recovery digest. Preserve all records. Keep unverified mail recovery and hosted passkey enrollment disabled.
2. Use the explicit all-service Access v1 → Developed transition on a single reviewed main SHA. Keep automatic staging held. Run the Developed checks, replay all accounts and games and complete the audit before traffic moves. Upgrade all readers and API instances before allowing personal starts. Keep the same images on retries. Check health against the manifest, hosted replay, reconnect, denial cases and offer mode before promotion.
3. Stop on mixed readers, failed replay, stale mutation, identity changes or head drift. Freeze writes. Once writes are possible, use the recorded compatible images or repair forward. The current main source at 6a19471 contains the same server and Shop readers as #228. No live recovery digest or history ID has been certified. Pause sales and reconcile payment obligations before any recovery. Do not use pre-Shop images for a ledger with outstanding orders or any projection 3 reader after starter writes.

## Earlier checks on 0.2.0

The original checks below cover #222 at c9f66c3 and the isolated price correction at 86afc72. They provide the before and after comparison and the two historical v3 streams.

| Source | Revision |
| --- | --- |
| Previous main with [#221](https://github.com/ramate-io/apa-kan/pull/221) and Access | `bb84b35f1ae14c2628a76ede0ad8db605c850fad` |
| Reviewed #222 head, 11 active PR checks passed | `b8451f327cce344e42e70e74cc385c16e88d23b4` |
| [Merged main](https://github.com/ramate-io/apa-kan/commit/c9f66c35e0cf82cc310e37ed36d1a5d4efff0a8c) | `c9f66c35e0cf82cc310e37ed36d1a5d4efff0a8c` |
| Identity of #222 and its merge only, verified by fetch and diff | `62847056d88066227aa6dad05c9f4527ac643080` |

The correction is a separate one-file PR. The files in this directory are evidence only. [#223](https://github.com/ramate-io/apa-kan/pull/223) and [#227](https://github.com/ramate-io/apa-kan/pull/227) remain separate research drafts.

## Phone-first correction

Starting a draft at phone width hid all 27 individual cost labels. A first pick updated the total to 3/17 but left the teal selection disc blank. Starting at desktop width worked. Resizing an affected session to desktop did not recover the labels. This occurred on account and offline paths. The original automated smoke checked draft completion and totals, which still worked.

[PR #228](https://github.com/ramate-io/apa-kan/pull/228) changes only [the label and badge hierarchy](https://github.com/ramate-io/apa-kan/blob/86afc7237a46e1e779cd77ed56246a15a92b75ce/apa-kan/game/src/ui/desk/draft.rs#L152). Parenting text to the disc guarantees the background draws first. The enabled actions, picker, prices, rules and readers are unchanged. The main and corrected builds used independent disposable accounts.

| Main at 390 × 844 | Corrected at 390 × 844 |
| --- | --- |
| ![Total updates, badge is empty](frames/before/selected.png) | ![Tile prices visible, selected tile shows minus three](frames/after/selected.png) |

| Fresh browser path | Main | Corrected |
| --- | --- | --- |
| Draft before first pick | [0/27](frames/before/draft.png) | [27/27](frames/after/draft.png) |
| Selected | [0/27](frames/before/selected.png) | [27/27](frames/after/selected.png) |
| 390 × 930 | [0/27](frames/before/selected-390-930.png) | [27/27](frames/after/selected-390-930.png) |
| Resize to 1280 × 800 | [0/27](frames/before/selected-1280-800.png) | [27/27](frames/after/selected-1280-800.png) |
| Back to 390 × 844 | [0/27](frames/before/selected-390-844.png) | [27/27](frames/after/selected-390-844.png) |
| 320 × 640 | [0/27](frames/before/selected-320-640.png) | [27/27](frames/after/selected-320-640.png) |

Counts use contrasting pixels inside the cost discs. The check detects missing text. Visual inspection confirmed signs and the selected cost in the 390- and 320-pixel views. Individual amounts still come from the same core function.

## Build checks

| Revision | Evidence |
| --- | --- |
| Merged main | All 12 workflows succeeded. [Workspace release](https://github.com/ramate-io/apa-kan/actions/runs/51731344725) counted 811 passed, zero failed, two ignored. [Delivery](https://github.com/ramate-io/apa-kan/actions/runs/51731344631) validated and skipped deployment. [Web](https://github.com/ramate-io/apa-kan/actions/runs/51731344521) passed account acceptance and browser smoke. [Bundle](https://github.com/ramate-io/apa-kan/actions/runs/51731344521/artifacts/17827233913) · [Gallery](https://github.com/ramate-io/apa-kan/actions/runs/51731344521/artifacts/17829213281) |
| Correction | All 11 active checks passed. [Workspace release](https://github.com/ramate-io/apa-kan/actions/runs/51736022592) counted 811 passed, zero failed, two ignored. [Web](https://github.com/ramate-io/apa-kan/actions/runs/51736056962) passed. [Corrected bundle](https://github.com/ramate-io/apa-kan/actions/runs/51736056962/artifacts/17830550339) · [Gallery](https://github.com/ramate-io/apa-kan/actions/runs/51736056962/artifacts/17829109793) |
| Both source trees locally | Release profile, 486 core and 147 client tests passed. One ignored artwork generator. Both optimized WASM builds passed. The workspace exceptions were the atlas generator and a native UDP test. |

The corrected CI archive SHA-256 is `5532c9541d18afbef1c974d5cade15fb0090a74d15dd3c3ca6e3c17007105381`. The merged [CI bundle](https://github.com/ramate-io/apa-kan/actions/runs/51731344521/artifacts/17827233913) archive SHA-256 is `78f86ba2e770c0182dd7713f971c3bb27a126ecd347aa903f55a28d41d82c9b8`. CI artifacts expire. The corrected local optimized WASM was 48,501,313 bytes, 16,224,859 gzipped, SHA-256 `3d663548c8dea9f5aad1d895c34f00bf2cf8a851ee24aaa4ef8c8bbdfbcfcf93`.

## Browser acceptance

Playwright 1.65.1 drove headless Chromium with WebGL2 on SwiftShader. These are automated browser runs on disposable accounts. Phone captures use emulated viewports. Real-device responsiveness and first-time human completion time remain unmeasured. On main the host page watchdog woke the frame loop eight times in local checks and 48 times in signed play. Software rendering limits the value of latency measurements.

| Check | Desktop | Phone |
| --- | --- | --- |
| First entry | [Welcome](frames/tutorial-desktop-00-welcome.png) | [Touch](frames/tutorial-phone-00-welcome.png) · [320 px](frames/tutorial-narrow-00-welcome.png) · [Rotation](frames/tutorial-phone-11-landscape.png) |
| Practice | [Pending Fan](frames/tutorial-desktop-26-pending-hold.png) · [Reply](frames/tutorial-desktop-27-hold.png) | [Broken Fan](frames/tutorial-phone-24-broken-fan.png) · [Claim](frames/tutorial-phone-26-pending-hold.png) · [Win](frames/tutorial-phone-27-hold.png) · [320 px](frames/tutorial-narrow-27-hold.png) |
| Help and local game | [Families](frames/developed-guide-desktop.png) · [Reserves](frames/developed-draft-desktop.png) · [Opening](frames/developed-play-desktop.png) | [Families](frames/developed-guide-phone.png) · [Reserves](frames/developed-draft-phone.png) · [Opening](frames/developed-play-phone.png) |
| Bot and puzzle | [Bot turns](frames/04-offline-moves.png) · [Puzzle](frames/24-puzzle-play.png) | [Bot game with one queued tile](frames/04d-phone-characters.png) |

All seven tutorial profiles passed. They covered welcome, skip, Help replay, reload and resume, blocked storage, direct routes, keyboard, touch, rotation, incorrect answers, inspection, hints, the puzzle miniature and the opposing Fan. Practice preserved unrelated progress and made no match writes or sockets after account handoff. Hot-seat draft took 26 inputs for the two rounds with automatic reveal and both opening moves followed. The account-bound collection preserved 27 faces in display order across reload. No Classic or automatic deal appeared in the bot lobby.

### Corrected build with the account service unavailable

A separate phone-first Playwright context received three simulated 503 responses to account requests and issued no writes. The offline deck key stayed stable. RGB comparison of the 390 × 844 screenshots in the grid rectangle from (0,272) up to (390,680), excluding the upper bounds, found zero differing pixels in each reload comparison and between P1 and bot mode. P1 and P2 differed at 51,103 pixels. The local secret draft and bot draft used actual canvas input.

| Seat | Original | Reload | Other checks |
| --- | --- | --- | --- |
| P1 | [Local](frames/offline/local-p1.png) | [Restored](frames/offline/reloaded-p1.png) | [Same collection](frames/offline/bot-p1.png) |
| Guest | [Local](frames/offline/local-p2.png) | [Restored](frames/offline/reloaded-p2.png) | [Reserves](frames/offline/bot-reserves.png) · [Three exchanges](frames/offline/bot-game.png) |

### Corrected signed game

The corrected bundle completed another two-browser challenge against the same isolated server. After both signed rounds and 17 actions P1 held Fan on 0, 6, 9, 12. P2 reloaded at sequence 28. The exact masks and signed head survived. P2 played ADD at 5. The four sites survived and P1 won at sequence 29. [All checkpoints and the route](corrected.json) were captured. Fresh client reconstruction agreed on all 29 commits, 18 incoming previews and two pending restores. The queue stayed empty. The software watchdog woke the loop 62 times.

| Stage | Desktop | Phone |
| --- | --- | --- |
| Pending Fan | [P2 before](frames/signed/before-reload-desktop.png) | [Before](frames/signed/before-reload-phone.png) |
| Reconnected P2 | [Restored](frames/signed/reconnected-desktop.png) | [Restored](frames/signed/reconnected-phone.png) |
| P1 won | [P1](frames/signed/result-desktop.png) · [P2](frames/signed/result-other.png) | [Outcome](frames/signed/result-phone.png) |

## The decisive reply on main

Two isolated Chromium contexts on an optimized local bundle created a private starter challenge and signed both draft rounds against a temporary SQLite host. A cooperative route finder used legal actions from the completed draft. Playwright selected tiles and sites on the real canvas. No actions were inserted directly into the ledger.

| Stage | Desktop | 390 × 844 |
| --- | --- | --- |
| P2 held Wheel on 1, 3, 18, 21 after action 20 | [Before reload](frames/before-reload-desktop.png) | [Phone](frames/before-reload-phone.png) |
| Replying P1 reloaded the same invitation at sequence 31 | [Reconnected](frames/reconnected-desktop.png) | [Phone](frames/reconnected-phone.png) |
| P1 added at 20. All four sites survived and P2 won at sequence 32 | [P1](frames/result-desktop.png) · [P2](frames/result-other.png) | [Phone](frames/result-phone.png) |

![P1 facing the pending Wheel after reconnect](frames/reconnected-desktop.png)

[Moves, pending sites, queue and signed heads](record.json) include 23 checkpoints covering setup, every turn and the duplicate reload state. The two contexts fetched identical projections. Full transaction replay agreed with the server at every checkpoint. Both pages received the expected socket head and their canvas snapshots agreed on turn, status and pending masks. The displayed queue was empty. Re-deriving both 27-tile collections with reversed seats preserved IDs and faces.

For the internal board and queue, the browser hook exposes only part of the position. A second check fed the actual signed stream into two fresh production client sessions. It compared tiles with ownership, benches, queue order, exact masks, legal actions, result and the full view to prefix replay after each commit. It also exercised incoming provisional previews offline, then rebuilt both seats from pending snapshots. Direct peer transport was outside this run.

| Disposable stream | Commits | Previews matched | Pending restores | Maximum FIFO |
| --- | ---: | ---: | ---: | ---: |
| New starter v4 | 32 | 21 | 2 | 0 |
| Historical v3 signed draft | 40 | 29 | 0 | 2 |
| Historical v3 automatic | 65 | 62 | 2 | 2 |

Both v3 transcripts came from earlier #221 disposable sessions. All 105 serialized prefix views, including both terminal heads, compared byte for byte between `9e12317` and the candidate. The SHA-256 digests of newline-delimited views are `065e3241c4372ad801f0d524adf17b5476a69f0ff4178c4ffc3a7e83cdc1264a` for the signed draft and `de4c6ef108742d43ee9f90941613bc7778128ae63cabc30efe9e67b8dd2baec9` for automatic. Raw session data stays local.

## Rules and setup

- Local, bot and private hosted play use corrected Developed C. The lobby keeps a personal deck and stable guest. Offline play uses a device seed with session-only fallback when storage is blocked. No economic inventory is created. New private challenges sign `game.create_starter_v1` with account-derived starters and a mandatory draft.
- Each 27-tile collection supplies seven secret picks, then four more after reveal. Cost at most 17 includes emblems. Physical limits are five rings per color and six each of bead, braid and zag. Core and UI fixtures distinguish 17 rings costing 18 from 18 rings costing 17.
- Pattern Help lists 24 Long Crescents, 12 Twins, five Crowns, five Double Triangles, four Wheels and five Fans. That is 55 masks per side excluding own home. The tutorial breaks the opponent's Fan at 0, 1, 3, 21 using SWAP 18↔0. A different Fan at 0, 9, 12, 16 survives the legal reply at 7.
- ADD follows opening obligations. Unsupported MOVE fails. Neutral support can suffice. SWAP exchanges adjacent normal singles with both origins protected for two actions. RECOVER takes the oldest shared tile and skips surround resolution. Normal and braid failures add zero pressure. Beads and zags can generate pressure. Local removals resolve together before a single simultaneous surround pass on the surviving board.
- The release suite covers a banned suicide ADD, its simultaneous opposing removal exception, SWAP routing, both return windows, lockout and both Hold outcomes. [Additional fixture](checks/hold224.rs) tests a defensive SWAP at 0↔9. A replacement at 9 flips back on neutral contacts and preserves Wheel at 1, 3, 6, 9. With a zag, removal at 0 opens the surround and breaks Hold.
- Existing v1 continuations retain signed rules. New v1 creation is rejected. Explicit v3 creation and old streams retain match-seeded deals. [Server cases](../../apa-kan/server/tests/e2e_games.rs) reject stale commits (409) and invalid reveals (422) before mutation. [Client cases](../../apa-kan/net/tests/reconciliation.rs) reject swapped seeds, changed accounts and relabelled v3. [Historical fixture](../../apa-kan/server/src/games.rs) covers signed v1 replay and cache reload.

## Original 0.2.0 compatibility checks

[Health](health224.json) matched the [manifest](../../deploy/gcp/compatibility.json) exactly. API 1, transaction `apa-kan/tx/v1`, rules 3, projection 4, epoch 0, bench reader 2 and admin Access 1. All 17 rollout tests passed. Nine synthetic selections also checked cross-version rejection and same-reader recovery. The ordinary bench checkpoint cannot bypass projection equality.

1. Follow [account cutover](../../packaging/web/ACCOUNTS.md), [hosted compatibility](../../apa-kan/net/README.md#deployment-and-rollback) and [Access and release guidance](../../deploy/gcp/README.md). Verify running manifests, approved migration path and history. Pin and rehearse a compatible rollback image. Preserve account mappings, chain ID, origin, keys, credentials, ledger and private records. Replay a disposable copy before changing readers.
2. Quiesce old writers and keep starter creation disabled. Coordinate the whole release for first Access activation. Upgrade API instances, audit and replay tools, admin and clients, in that order. Drain stale clients. Verify health, identities, historical replay, signed draft, pending reconnect and the reader checkpoint before opening writes.
3. Stop for mixed readers, changed identities, mismatched health, divergent heads, replay failure, stale mutation or failed reconnect. Freeze writes and retain the ledger. Before new writes, recover only to a release compatible with everything present. After starter writes retain a v4-capable reader and repair forward. The previous main and maintenance lines cannot replay new starter records.
4. Pre-Shop compatibility comparison only. Source [7246f62](https://github.com/ramate-io/apa-kan/commit/7246f6254cadf250f4d7588e2d532f90d534bc24) differs only in the smoke driver. It shares reader defects if any emerge. No live image digest or release history ID has been verified. Keep the automatic transition gate in place.

## Reproduction

Copy this `docs/web-224` directory to a fresh checkout at `e41ece938207f2f2c226ab4783cabb988fc41710`. Use the evidence branch itself for the original merged build or 86afc72 for the initial fix. The added examples, test and patch are standalone checks. They do not alter the served game. The original local optimized bundle used wasm-bindgen 0.2.129 and Binaryen 133 with `-Oz`. On merged main the game WASM was 48,488,000 bytes, 16,219,347 gzipped, SHA-256 `be19669417454a649de8ed1634ac91139a1928f9768e22cfea167d15c6597762`. URLs are loopback only.

```sh
set -eu
ev=docs/web-224/checks
mkdir -p apa-kan/core/tests apa-kan/tx/examples apa-kan/net/examples
cp "$ev/hold224.rs" apa-kan/core/tests/
cp "$ev/accept224.rs" apa-kan/tx/examples/
cp "$ev/sessions224.rs" apa-kan/net/examples/
cargo test --release --locked --no-default-features -p apa-kan-core -p apa-kan --lib -- --test-threads=2
cargo test --release --locked -p apa-kan-core --test hold224
(cd deploy/gcp && python3 -m unittest test_rollout)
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
patch -s -o - "$driver/smoke.mjs" "$ev/hold.patch" > "$driver/check224.mjs"
SMOKE_ONLY_HOSTED=1 SMOKE_HOSTED=1 SMOKE_OUT="$d/signed" node "$driver/check224.mjs"
```

The extended driver writes the disposable host stream and projection to a fresh `/tmp/check-224-*` directory. Run `cargo run --locked -p apa-kan-net --example sessions224 -- /path/to/stream` on that stream. New accounts change the decks and legal line. The bounded route search can fail on a different deal. For a historical game, [historycheck224.rs](checks/historycheck224.rs) accepts a JSON object containing the signed transaction array `txs` and terminal `head`. Run it as a tx example on the two revisions and compare stdout with `cmp`.

To reproduce the price regression, run the following while the local services above are running. Use a fresh output directory per revision, the same Playwright dependencies and Python with Pillow installed. Compare the selected cost against the displayed total. The check exits nonzero on the affected phone-first build.

```sh
sed '/^let code = 0;/,$d' "$driver/smoke.mjs" > "$driver/badges224.mjs"
cat "$ev/badges.mjs" >> "$driver/badges224.mjs"
SMOKE_OUT="$d/badges" node "$driver/badges224.mjs"
python3 "$ev/badges.py" "$d/badges"
```
