# Ododo web client (wasm32-unknown-unknown)

The browser handles account entry, recovery and key management through native form controls. Bevy owns the game canvas, including home, the lobby and matches. The static host also handles focus, resize and external links.

## Build and serve

```bash
nix develop   # optional; rust-toolchain includes wasm32-unknown-unknown
packaging/scripts/build-web.sh
packaging/scripts/serve-web.sh   # http://127.0.0.1:8080/
```

`build-web.sh` compiles the `apa-kan` binary for `wasm32-unknown-unknown` with WebGL2, runs `wasm-bindgen --target web`, optionally `wasm-opt -Oz`, builds the smaller account WASM module, copies the account controls and `apa-kan/game/web/index.html`, and writes `dist/web/size.txt`.

`wasm-bindgen-cli` must equal the `wasm-bindgen` version in `Cargo.lock` (the bindgen schema changes between releases). `build-web.sh` reads that version, uses a matching `wasm-bindgen` from `PATH` if there is one, and otherwise installs exactly that version into `.tools/wasm-bindgen-<version>/` (git-ignored). It stops with a fix-it command instead of writing a half bundle.

## Browser smoke test (Kestrel)

One command builds the bundle and runs the smoke as a [Kestrel](https://github.com/ramate-io/kestrel) orchestration:

```bash
cargo run --release -p apa-kan-smoke -- --build            # offline bot game + Settings
cargo run --release -p apa-kan-smoke -- --build --hosted   # + hosted create/join/move (stacks with server routes)
```

Needs `node` (18+) and `python3`. Set `CHROMIUM_PATH` to use an existing Chromium binary. The orchestration (`apa-kan/smoke`):

1. runs `build-web.sh` (`--build`; omit it to reuse `dist/web`), builds `apa-kan-server`, and installs the Playwright driver in `packaging/web/smoke` on first use;
2. spawns `apa-kan-server` and a static server for the bundle as Kestrel processes on free ports, each gated on its ready line;
3. runs `packaging/web/smoke/smoke.mjs` in headless Chromium (SwiftShader WebGL2): load, puzzle tabs, collection persistence, Head-to-Head → Bot → View deck → Lock in deck, the opening eleven, tile inspection, three moves, both tile styles at desktop and portrait sizes, a Settings preference reload, and Crown Ascent with zoom, a matching leaf, undo, deal changes, retry and give up, plus opponent inspection and opening routes on Lily Delta and Peacock Court; with `--hosted`, a second browser context opens the invite link and verifies moves from both seats, server push and guest reconnection;
4. kills both processes.

It fails on any page error, console error, wasm panic, failed request, or missing canvas. Screenshots and `console.log` go to `smoke-out/`. CI (`Web WASM`) runs the same command and uploads them.

The canvas has no DOM to query, so with `?smoke` in the URL the game writes a JSON snapshot (button labels and centres, and the canvas points for one legal move) to `#bevy-canvas[data-apakan-smoke]`; see `apa-kan/game/src/ui/smoke.rs`. The driver only clicks; it never changes game state directly.

WebGPU is a trivial feature override, not the default:

```bash
cargo build -p apa-kan --bin apa-kan --release --target wasm32-unknown-unknown --features webgpu
```

## Host and domain

Serve Ododo at the origin root, for example `https://ododo.org/` or `https://staging.ododo.org/`. This keeps the JavaScript and WebAssembly paths valid when a player opens a link to `/game/<id>` directly. `apa-kan/game/web/index.html` carries `apakan:*` meta tags that [`host.rs`](../../apa-kan/game/src/host.rs) reads at startup:

| Meta tag | Env var | When unset |
|---|---|---|
| `apakan:public-url` | `APAKAN_PUBLIC_URL` | `window.location.origin` |
| `apakan:api-url` | `APAKAN_API_URL` | online invitations unavailable |
| `apakan:market-url` | `APAKAN_MARKET_URL` | `https://symbolic.software/` |
| `apakan:payment-url` | `APAKAN_PAYMENT_URL` | `https://symbolic.software/` |
| `apakan:legal-url` | `APAKAN_LEGAL_URL` | the repo `LICENSE.md` |

`packaging/scripts/configure-web-host.sh` fills them. `build-web.sh` runs it at build time, and the Docker image runs it again at container start, so one image serves any domain:

```bash
APAKAN_PUBLIC_URL=https://play.example packaging/scripts/build-web.sh
docker run --rm -p 8080:80 -e APAKAN_PUBLIC_URL=https://play.example -e APAKAN_API_URL=https://api.play.example apa-kan-web
```

Native builds take the same env vars, or `--public-url` / `--api-url`. Settings shows the resolved host.

## Offline Divisions

Head-to-Head → Bot → **Play offline divisions** plays a rated bot ladder with no server. It follows the core-split RFC's divisions decision: a bot ladder, separate from human games and from the account Elo.

- Everyone starts at 1000 Elo in Bronze. K = 32, floor 100.
- Bands (floor → opponent): Bronze 0 → mcts 80 ms, Silver 1100 → mcts 150 ms, Gold 1250 → mcts 600 ms, Platinum 1400 → mcts 1 s, Diamond 1550 → mcts 2.5 s. The band only sets which existing bot plays and its think budget.
- Provisional progression defaults (not measured strengths): each bot plays at a fixed rating (900 / 1150 / 1300 / 1450 / 1600). Your Elo moves against it.
- A finished game is rated once. Leaving an unfinished game does not rate it.
- The ladder is saved in `localStorage` (`apakan.divisions.v1`) on web, and in `$XDG_DATA_HOME/apa-kan/apakan.divisions.v1.json` on native (override with `APAKAN_DIVISIONS_FILE`).
- Deep link: `#/h2h?reward=divisions`.

## Deep links

Incoming links use the same platform-neutral hooks as Android (#95) and iOS (#96): `open_url`, `IncomingUrl { uri }`, and `push_incoming_url`. The host page’s location (`/game/<id>`, `#/h2h`, `apakan://…`) is pushed into that queue; Bevy routes it.

The same [`Route`](../../apa-kan/game/src/route.rs) parser handles:

| Web | Native |
|---|---|
| `/` or `#/` | `apakan://home` |
| `/h2h` or `#/h2h` | `apakan://h2h` |
| `/game/<id>` or `#/game/<id>` | `apakan://game/<id>` |
| `/tiles`, `/market`, `/settings`, `/puzzles` | `apakan://tiles` … |

Hash routes work on any static file server. Path routes need a SPA fallback (see `nginx.conf`). Query pairs such as `#/h2h?opponent=bot&bot=minimax&time=2+1` are applied to the lobby.

## Server-hosted games (`/game/<id>`)

Set an API URL to open invitations. The host serves a game at `/game/<id>` or `#/game/<id>`. See [multiplayer setup and tests](../../apa-kan/net/README.md).

The server commits signed transactions and exposes derived views. Most writes use `POST /v1/tx`. Device rendezvous and verified mail have dedicated routes that enforce consent before committing signed account transactions. See the [ledger design](../../apa-kan/ledger/DESIGN.md).

- **`apa-kan-tx`**: the envelope `{ body: { domain, chain, stream, seq, prev, signer, signer_vk, payload }, sig }`, signed with the account crate's ML-DSA-65 scheme, and the deterministic state machines for `game/<id>`, `account/<id>`, and `admin/<topic>` (today `admin/roles`).
- **`apa-kan-ledger`**: append-only, hash-linked log per stream (`game/<id>`, `account/<id>`, `admin/roles`), CAS on `(seq, prev)`; memory, SQLite, or Postgres (`APAKAN_LEDGER_URL`).
- **`apa-kan-view`**: `HostedGameView` (phase, stream head, seat claims, and the `GameView` with board, legal actions, and a replayable `GameRecord`), `AccountView`, `RolesView`.

| Route | Does |
|---|---|
| `GET /v1/ledger` | `{ domain, chain, backend, operator }` for signing |
| `POST /v1/tx` | Apply one signed transaction: `200 { receipt, view }`, or a typed error: `400 bad_envelope / wrong_chain`, `401 bad_signature / key_not_authorized`, `403 unauthorized`, `409 stale_seq / prev_mismatch / wrong_phase / not_your_turn / game_over / rejected / too_early`, `422 illegal / bad_reveal`, `503 host` |
| `GET /v1/games/<id>` | `HostedGameView` |
| `GET /v1/games/<id>/live` | WebSocket commits and authenticated signaling |
| `GET /v1/games/<id>/txs?from=n` | Committed signed transactions from `n` |
| `GET /v1/accounts/<id>` | `AccountView` + tiles and rating |
| `GET /v1/accounts/<id>/keys` | The account's keys and their status |
| `POST /v1/accounts/<id>/passkeys/<credential>` | Read the passkey-wrapped seed; body `{ access_key }` (PRF-derived), 403 on a wrong key |
| `GET /v1/admin/roles` | Administrator-only compatibility view of roles |
| `GET /v1/admin/access` | Administrators and delegators can read visible grants and the current signing head, with optional `?account=<id>` lookup |
| `GET /v1/auth/me` | Current capabilities for an authenticated account |

Set `APAKAN_CHAIN_ID` per deployment so transactions can't be replayed across hosts, and `APAKAN_OPERATOR_SEED` (64 hex) to a stable secret: the operator signs verified recovery attestations and must not change for a chain. `APAKAN_RECOVERY_COOLDOWN_SECS` (default 86400) and `APAKAN_RECOVERY_CHALLENGE_TIMEOUT_SECS` (default 900) set the legacy recovery retry cooldown and how long an unchallenged request lives; like the operator, keep them fixed for a chain. CORS allows any origin (auth is in the signed body, never cookies); set `APAKAN_CORS_ORIGINS=https://play.example` to restrict it.

### Player accounts

Create saves an encrypted signing key locally and registers it. Returning players normally go straight to the game. Passkey backup and the optional passkey lock are separate choices. Claim restores an existing signer with a compatible passkey, 24 words or an account-aware export. Device linking adds a separate key. Verified email allows an existing key to approve a new signer now, or the claimant to replace all keys after 72 hours.

See [account acceptance and release notes](ACCOUNTS.md), [browser identity](IDENTITY.md) and [mail configuration](../../apa-kan/server/MAIL.md). Native clients retain `APAKAN_KEY_FILE` and `APAKAN_RECOVERY_PHRASE`.

### Game invitations

**Head-to-Head → Challenge → Create challenge** copies an invitation. A second account opens the link to join. Each player brings a preselected eleven. The client handles signed commitments and reveals automatically. Other visitors can spectate once both seats are taken.

**Tiles → Decks → Manage owned tiles** or **Shop → My tiles** shows your delivered copies. Choose **Use in deck** and replace a slot. Each copy can occupy one slot. View the online deck to restore one starter tile or all 27. Copies belong to the account. Choices are saved in this browser and apply only to new online challenges. Account sign-in checks the saved choices against private receipts. A receipt outage leaves the starter available. The server checks ownership again at create and join. The selected copy IDs, designs and slot numbers are part of the public signed game record. Receipts remain private.

Production accepts paid, delivered live copies. Staging sandbox copies work only on staging. Demo copies are preview only. Local and bot games always use the original starter.

Your starter collection is reproducible from your public account ID. **Tiles → Decks** stores named selections locally for this collection. Names and active selections stay on this device. Browser storage restrictions can make changes temporary. Offline guests use a local seed. The second local player uses a separate guest collection. Changing a selected owned copy can invalidate a saved deck, even when the replacement has the same design.

The current client chooses all eleven before the opening reveal. It pins the ordered selection for the deal so that another tab or a restart cannot change its last four through the editor. A missing or conflicting selection during recovery may require manual input. The server still accepts the existing two signed rounds. Older clients can still choose their final four after seeing the opening. Enforcing simultaneous eleven-tile selection across all clients would require a protocol change.

Hosted smoke exercises both signed rounds in two browser contexts. The driver checks both revealed elevens, move delivery and reconnect. It never reads secret choices. Set `SMOKE_HOLD=1` for a local hand-off and placement guide check. When updating a deployment, upgrade the server before clients that create personal deck games.

### Tutorial and puzzle verification

From the repository root, build the release WASM bundle and run the browser driver against a disposable server. Use the matching wasm-bindgen and a current Binaryen as described above. The build log reports whether wasm-opt ran.

```sh
cargo fmt --all --check
cargo test --locked -p apa-kan-core --lib puzzle:: -- --nocapture
cargo test --locked -p apa-kan --no-default-features --lib
SMOKE_TUTORIAL=all SMOKE_HOLD=1 SMOKE_PUZZLES=1 cargo run --release --locked -p apa-kan-smoke -- --build --hosted --out smoke-out
```

Open `smoke-out/tutorial.html` with its PNG files in place. The web CI artifact includes the gallery, contact sheet and console log. All touch input here is Chromium emulation. Use a physical device separately for OS gestures and touch latency.

To reproduce one case on an existing build, serve `dist/web` on loopback and run the Node driver from the repository root. Install dependencies in `packaging/web/smoke` first.

```sh
SMOKE_URL=http://127.0.0.1:4173 SMOKE_TUTORIAL_ONLY=1 SMOKE_TUTORIAL=handoff node packaging/web/smoke/smoke.mjs
```

- Replace both tutorial flags with `SMOKE_DENSITY=2` to check the puzzle canvas and WebGL drawing buffer at 2×, including a resize. Use `1` and `3` for the other display scales. This profile also checks that selecting and placing a tile reuse the illustration.
- `SMOKE_TUTORIAL=all` covers practice, all three learning playlists, keyboard-only Sprout, the control tips, the six earlier introductory boards and local Head-to-Head. Single profiles are `desktop`, `phone`, `narrow`, `handoff`, `migration`, `tactics`, `skip`, `blocked`, `routes` and `play`.
- To run a group independently, replace `SMOKE_TUTORIAL=handoff` with `SMOKE_PLAYLISTS=1` for First Steps, Warm-ups and One New Rule, `SMOKE_CONTROLS=1` for keyboard, camera and tips, `SMOKE_HOLD=1` for local play and phone focus, or `SMOKE_PUZZLES=1` for the six earlier Beginner and Intermediate boards. Omit `SMOKE_TUTORIAL_ONLY` to also exercise the timed bot match and historical puzzle routes.
- See the [walkthrough](../../docs/tutorial/README.md) for local save behavior and the [puzzle proofs](../../docs/puzzle-bounds.md) for exact moves and counts. After changing catalog order or art, regenerate the cover sheet with `cargo test --locked -p apa-kan --no-default-features --lib puzzle_atlas -- --ignored` and rerun the catalog test.

To review the puzzle header and inline tips, compare `playlist-phone-inspect-tip.png` with `playlist-phone-inspect-selected.png`. The pointer must remain on the guardian while a tile is selected and placed. Check `controls-phone-landscape.png` for a clear board center and visible toolbar after rotation. In `controls-desktop-fit-tip.png` the pointer targets Recenter. The restored view should keep the original score and hand.

Ship the full web bundle, including the signing worker. The desktop, browser
and mobile clients use HTTP writes and WebSocket commits. The 1.5 second
poll is reserved for outages. Both seats must opt in to direct previews.
See [proxy and privacy settings](../../apa-kan/server/LIVE.md).

## Bot search (no tab freeze)

The live client **time-slices** search (~8 ms per animation frame) via `Searcher::think_slice`. The minimax TT and MCTS tree stay in the Bevy world.

A web worker was rejected: `wasm32-unknown-unknown` has no threads without `atomics` + `SharedArrayBuffer` (COOP/COEP headers), and the transposition table is too large to clone into a worker each ply. Root-parallel MCTS (`mcts_root_threads > 1`) is forced to 1 on wasm.

`getrandom` uses the `wasm_js` backend (`--cfg getrandom_backend="wasm_js"` in `.cargo/config.toml`). `android-native-activity` is a target-cfg Android feature and is not in the wasm graph.

## Docker / static hosting

```bash
packaging/scripts/build-web.sh
docker build -f packaging/web/Dockerfile -t apa-kan-web .
docker run --rm -p 8080:80 apa-kan-web
```

Any static host (GitHub Pages, nginx, S3+CloudFront) can serve `dist/web/`. For path-style deep links, configure a fallback to `index.html`.
