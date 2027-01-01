# Hosted multiplayer

Use **server only** by default. WebSocket delivery removed most of the
polling delay in the local trials. Direct previews can help on individual
turns, but require both players to consent to disclosing network addresses.
Internet and mobile success rates and frame presentation latency are still
unknown.

## Play locally

Use a development machine with Rust and the repository's desktop dependencies.
Run from the workspace root in three terminals. The test server listens on all
interfaces, so use a trusted network. The temporary directory keeps a fresh
operator key and SQLite database together for restarts.

```sh
# Terminal 1
data=$(mktemp -d)
PORT=3123 APA_KAN_DATABASE_URL="$data/test.db" APAKAN_LEDGER_URL="sqlite:$data/test.db" \
  APAKAN_OPERATOR_SEED_FILE="$data/operator.seed" cargo run --locked -p apa-kan-server

# Terminal 2
APAKAN_API_URL=http://127.0.0.1:3123 cargo run --locked -p apa-kan -- --shell

# Terminal 3, after creating an invitation
read -r -p 'Game ID from the invitation: ' game
APAKAN_API_URL=http://127.0.0.1:3123 cargo run --locked -p apa-kan -- --join-game "$game"
```

Choose **Head-to-Head → Challenge** and press **Create challenge**.
Use **View deck** to review the saved starter first. The client commits the saved
eleven in two signed rounds of seven and four.
Copy only the ID after `apakan://game/` from terminal 2 into terminal 3.
These processes get different guest accounts.
For persistence, set a different private `APAKAN_KEY_FILE` per seat before
launching and use `umask 077`. Never reuse a development key in production.

New matches use J7 with Crown, Seed and Bulb. Choose 11 of 27 tiles for at most
22 points and 22 movement, with at most five rings per color and six each of zag, braid
and bead. Each tile costs its ring count plus its emblem adjustment,
with a minimum of zero. A single-ring Rosette can complete a full budget.

With manual benches, pick seven tiles in order and lock them in. Once both
players commit, their clients reveal the picks to the server. Choose four
reserves after inspecting both openings. The same two-step protocol applies.
All eight writes go through signed HTTP. The board opens after the last
validated reveal. If a process restarts mid-round, use the same key and
repeat the same ordered picks. Ordinary reconnection keeps the picks in
memory. A player withholding a reveal can stall setup. No timeout awards a win.

For the browser, run the following with the server still running. Use a
separate browser profile for the other seat, or join from terminal 3.

```sh
APAKAN_API_URL=http://127.0.0.1:3123 packaging/scripts/build-web.sh
packaging/scripts/serve-web.sh
```

Open [the local client](http://127.0.0.1:8080/). Deploy the entire web bundle,
including `sign-worker.js`, `apa-kan-sign.js`, its WASM and the generated
snippets. Serve modules and WASM with their correct content types and allow
same-origin workers. A missing worker fails the move. Mobile builds can set
`APAKAN_API_URL` at build time. Use HTTPS on devices.

## Deployment and rollback

The release manifest declares rules 6, game projection 7 and bench draft reader 3.
New challenges sign `game.create_owned_v2` and `game.join_owned_v1` even when
both players keep their starters. Each seat binds its replacements to the match.
Old `game.join` transactions can take an open v5 or v7 seat using the starter.
Reconnecting clients reject changed replacements for a seated account. Replay
derives both pools from the signed setup, independently of current receipts.

Upgrade every reader before accepting the first v7 challenge. Retain a v7 reader
on rollback. The signed create pins the rules before either player reveals.
Older v5 owned games retain Developed C, its six shapes and its 17-point limit. Existing `game.create_starter_v1` streams keep their v4 starter
decks and `game.create_v3` streams keep their match-seeded collections.
For the transition from older account rules, follow the
[account cutover](../../packaging/web/ACCOUNTS.md).

* Match-seeded games require a v3-aware host and client. Older servers cannot read
  streams beginning with `game.create_v3`. Every reader of a shared ledger
  needs v3 support before the first such game. Keep the rollout compatibility
  gate in place. A host that only supports v1 cannot safely take over.
* Reload a v1 invitation to finish an existing game under its signed rules.
  The current host accepts both automatic and manual v1 continuations.
  Old clients must update before creating a new game.
* Keep the same stable chain ID, operator key and shared ledger. Use TLS,
  allow the exact browser origin in `APAKAN_CORS_ORIGINS` and proxy WS upgrades
  to the app. See [nginx settings and signaling limits](../server/LIVE.md).
  Route a game's two sockets to the same instance for signaling. Each
  instance can independently catch up from the shared ledger.
* For direct testing only, select **Settings → New online games → Direct
  previews** on both devices before creation and join, or start both desktop
  processes with `APAKAN_DIRECT=1`. For separate networks, configure
  [self-hosted STUN](PEER.md) on UDP 3478 and set `APAKAN_STUN_URL`.
  No TURN or server preview relay is used.
* Select **Server only** on either seat for subsequent games. To end direct
  participation in an active game, reconnect to the same invitation with
  that option off and the same account. Reloading also loses the one-shot
  capability. To disable push as well, reject the upgrade route while
  keeping the HTTP API operational.

## Boundaries

[HostTransport and PeerTransport](src/lib.rs) isolate I/O. `HttpWebSocketHost`
submits signed writes, bootstraps from a view, resumes from the next ledger
index and full hash, and polls at 1.5 s intervals only in degraded mode.
`WebRtcPeer` owns disposable ICE generations. `NoPeer` and the deterministic
test transports need no network. The driver in [client.rs](src/client.rs)
drains callbacks on a caller-supplied clock. [Session](src/session.rs) alone
owns the confirmed position, cursor, private bench choice, one reversible ply
and one private reply. A matching commit preserves the current presentation.
Only a confirmed parent releases a legal reply. The host controls results.

Bevy drains updates before input. Preparing a legal move provides an immutable
body ID for presentation, optional 110–119 byte encrypted preview and signing
on a native worker or WASM module worker. Setup and account proofs still sign
synchronously. See [the ledger design](../ledger/DESIGN.md). The signed
creation tag determines the rules and setup procedure. Hosted views expose
that version before drafting. After setup the embedded record must use
the same version. Pending Holds carry the claimant and every exact site set.
Native and WASM clients use the same canonical rosette site numbers.

## Reproduce

```sh
cargo test --locked -p apa-kan-core -p apa-kan-account -p apa-kan-view -p apa-kan-tx \
  -p apa-kan-ledger -p apa-kan-server -p apa-kan-net
cargo test --locked -p apa-kan --lib
cargo check --locked -p apa-kan --target wasm32-unknown-unknown
python3 packaging/scripts/test-sign-worker.py
python3 apa-kan/net/bench/run.py apa-kan/net/bench
python3 apa-kan/net/bench/run.py apa-kan/net/bench --limit 200
```

[The mixed-client driver](tests/host_browser.py) includes the exact browser
build and test commands. Use `--draft --reconnect` for all eight signed
bench transactions and a fresh browser session after four moves. It compares
native and browser views at each ledger head, including pending Holds, legal
actions and results, then independently verifies the signed log. Use
[the ICE probes](PEER.md) separately. For fresh latency runs, use a clean
development host with port 3123 free.

```sh
cargo build --locked -p apa-kan-server --bin apa-kan-server --example poll
cargo build --locked -p apa-kan-net --features host,webrtc --example race
bin=${CARGO_TARGET_DIR:-target}/debug
python3 apa-kan/net/bench/run.py --bin "$bin" /tmp/apa-race
python3 apa-kan/net/bench/run.py --bin "$bin" --paced /tmp/apa-paced
```

Each output directory must be new. The script uses disposable databases,
fresh direct keys and the same public setup transcript for all paths in
one run. Different runs may yield different games. Never use these test keys
on a real network. Only timings and outcome counts are stored.

## Historical results and decision

These measurements predate Developed C. Reproduce the historical polling
fallback only with the [Ododo 0.2.0 clients](https://github.com/ramate-io/apa-kan/tree/329b205b6e8c17ac117a62ad44925d9130378cfb)
as `--bin` and the foundation server as `--old-server`. Both binaries need
to understand the same creation tag.

Foundation `bce6b5439a642f493615f76e0d040674cd6f7711`. The rapid runs used
the transport at `432d285` and the timing instrumentation in this branch.
The paced run and manual bench interoperability used the draft-capable
stack at `53f541a`. Linux x86-64, Rust 1.95 dev builds without debug symbols,
SQLite, local loopback, four shared CPUs with competing builds and tests.
Two real clients in one process use one monotonic clock. The polling control
uses the historical server, a 1.5 s cadence and staggered turn starts.
Each test plays the first legal action. The following are nearest-rank
**p50 / p95 / p99 in ms**, first 24 equivalent actions per path before
intentional disconnections. A dash means uninstrumented or inapplicable.

| Measurement | Historical HTTP | WS + NoPeer | WS + WebRTC |
|---|---:|---:|---:|
| Input to usable opponent state | 900.57 / 1506.47 / 1531.86 | 26.61 / 46.15 / 55.72 | 29.83 / 46.01 / 46.61 |
| Prepare, apply and attempt preview enqueue | — | 1.84 / 2.79 / 4.45 | 2.18 / 6.17 / 6.24 |
| Signing | 3.58 / 8.90 / 33.22 | 1.16 / 5.64 / 5.88 | 1.13 / 3.21 / 4.81 |
| Server admission | — | 4.31 / 7.39 / 8.46 | 4.25 / 7.60 / 9.88 |
| Ledger append | — | 1.44 / 4.45 / 5.29 | 3.47 / 6.28 / 6.29 |
| Input to both confirmed | 900.57 / 1506.47 / 1531.86 | 28.49 / 47.16 / 57.82 | 31.23 / 46.01 / 46.62 |

* [Rapid samples](bench/) include two complete 200-move matches with no
  corrections. Both replayed. Previews led on 4/24 moves before faults,
  saving 24.04 / 29.72 / 29.72 ms on those wins, and 34/200 overall,
  saving 28.50 / 92.55 / 93.89 ms on wins. The tick consuming a winning
  preview took 0.35 / 1.73 / 2.74 ms across those 34 moves. This starts
  at application drain, excluding any time waiting in the transport queue.
* With [350 ms between turns](bench/paced/), previews led on 17/24,
  saving 75.64 / 135.93 / 135.93 ms on wins. Opponent state took
  31.28 / 104.91 / 115.11 ms with previews and 79.64 / 164.53 / 454.51 ms
  with push alone. No corrections. CPU contention changed admission and
  signing times substantially. Within-move lead is more informative than
  subtracting medians across runs. The native channel drops sends while
  a prior send is buffered. These are small local samples.
* Setup from both client bootstraps to ready took 20.57 ms for push and
  1293.68 ms for direct (one rapid match each). After dropping both peer
  transports on move 25, the move committed on the host before re-pairing
  completed in 2056.19 ms. Simultaneous client network resets on move 45
  restored push in 17.43 ms and 13.36 ms respectively, with both direct
  channels back at 419.52 ms. Single observations on the same interface,
  including application backoff. No physical network change was made.
* The old server also accepted the new HTTP client without a WebSocket
  for 24 moves. Both seats matched replay. Opponent state took
  705.11 / 1398.27 / 1508.72 ms. The historical `post_us` column measures
  input through the POST response including signing. These controls have
  different turn timing and should not be used to compare polling algorithms.
* Chromium 156 on Linux and the native client completed separate NoPeer
  matches with automatic and manual benches, 200 actions apiece, respectively
  203 and 211 signed entries. Each seat made one bootstrap game GET. Both
  terminal views equaled full verified history. Browser worker signatures
  matched 21/21 prepared IDs. Wrong keys and a blocked script failed closed.
  Warm worker enqueue took 1.1 / 10.3 / 23.3 ms and worker through polling
  took 15.1 / 68.0 / 74.8 ms (20 jobs). The cold job took 15.4 and 246.4 ms.
* [ICE trials](PEER.md) succeeded for 8/8 native starts and 8/8 fresh
  generations. Managed Chromium produced no UDP candidates. No browser
  pair or mixed pair established a direct channel. The policy was left intact.
* [Deterministic tests](tests/reconciliation.rs) exercise drops, jitter,
  stale generations, contradictions, expired speculation, lost replies,
  duplicate HTTP/WS confirmation, concurrent picks and terminal play.
  [Server tests](../server/tests/e2e_live.rs) cover two instances, restart,
  signaling authorization and expiry. The UI regression checks history and
  interaction on promotion. Timing probes are headless. Set
  `APAKAN_NET_TIMING=1` to log frame-side milestones locally. Neither
  paint-to-display time nor a one-frame guarantee was measured. The rapid
  median already exceeds the 2 ms combined input-to-enqueue target.
* Linux desktop tests and WASM checks are separate from these headless
  matches. Android and iOS use the native transport code but had no SDK or
  physical-device run here. Verify mobile key persistence, resume, Wi-Fi and
  cellular transitions, public STUN, idle NAT, independent WAN loss and
  tail latency on real devices before reconsidering the default.

## Review order

The review branches are stacked. Read them in order and use the integration
branch for builds. Later layers contain the cross-component fixes.

1. [#181](https://github.com/ramate-io/apa-kan/pull/181) covers contracts, preparation and preview encoding.
2. [#182](https://github.com/ramate-io/apa-kan/pull/182) adds the host adapter.
3. [#183](https://github.com/ramate-io/apa-kan/pull/183) introduces session reconciliation.
4. [#184](https://github.com/ramate-io/apa-kan/pull/184) adds native and browser WebRTC.
5. [#186](https://github.com/ramate-io/apa-kan/pull/186) delivers durable updates and seat-scoped signaling.
6. [#187](https://github.com/ramate-io/apa-kan/pull/187) integrates both transports and the race harness.
7. [#194](https://github.com/ramate-io/apa-kan/pull/194) connects Bevy, worker signing and cross-platform board numbering.
8. [#195](https://github.com/ramate-io/apa-kan/pull/195) adds the signed bench protocol and picker.

The integration branch adds path-based worker loading, deal-specific private
salt derivation, cleanup, benchmark instrumentation and samples through
`4a59ef0db1874485e8cc6418e4f2076cd9357a31`. The final commit documents the
results. There are no infrastructure or production configuration changes.
