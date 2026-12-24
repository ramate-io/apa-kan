# Web client (wasm32-unknown-unknown)

Bevy owns the entire game UI (home, Head-to-Head lobby, match). This directory is a thin static host: a canvas, resize/focus, and `window.open` for external and payment links. There is no Dioxus chrome and no in-app browser.

## Build and serve

```bash
nix develop   # optional; rust-toolchain includes wasm32-unknown-unknown
packaging/scripts/build-web.sh
packaging/scripts/serve-web.sh   # http://127.0.0.1:8080/
```

`build-web.sh` compiles the `apa-kan` binary for `wasm32-unknown-unknown` with WebGL2, runs `wasm-bindgen --target web`, optionally `wasm-opt -Oz`, copies `apa-kan/game/web/index.html`, and writes `dist/web/size.txt`.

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
3. runs `packaging/web/smoke/smoke.mjs` in headless Chromium (SwiftShader WebGL2): load, Head-to-Head → Bot → Play, the setup picks, tile inspection, three moves, both tile styles at desktop and portrait sizes, a Settings preference reload, and Crown Ascent with zoom, a matching leaf, undo, deal changes, retry and give up, plus opponent inspection and opening routes on Lily Delta and Peacock Court; with `--hosted`, a second browser context opens the invite link and both sides make a move the other sees;
4. kills both processes.

It fails on any page error, console error, wasm panic, failed request, or missing canvas. Screenshots and `console.log` go to `smoke-out/`. CI (`Web WASM`) runs the same command and uploads them.

The canvas has no DOM to query, so with `?smoke` in the URL the game writes a JSON snapshot (button labels and centres, and the canvas points for one legal move) to `#bevy-canvas[data-apakan-smoke]`; see `apa-kan/game/src/ui/smoke.rs`. The driver only clicks; it never changes game state directly.

WebGPU is a trivial feature override, not the default:

```bash
cargo build -p apa-kan --bin apa-kan --release --target wasm32-unknown-unknown --features webgpu
```

## Host and domain

The web game gets its own domain, which is not chosen yet, so the client hardcodes no host. `apa-kan/game/web/index.html` carries `apakan:*` meta tags that [`host.rs`](../../apa-kan/game/src/host.rs) reads at startup:

| Meta tag | Env var | When unset |
|---|---|---|
| `apakan:public-url` | `APAKAN_PUBLIC_URL` | `window.location.origin` |
| `apakan:api-url` | `APAKAN_API_URL` | offline: `/game/<id>` stays a local seeded match |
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

Head-to-Head → Reward → **Divisions (offline)** plays a rated bot ladder with no server. It follows the core-split RFC's divisions decision: a bot ladder, separate from human games and from the account Elo.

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
| `/market`, `/settings`, `/puzzles` | `apakan://market` … |

Hash routes work on any static file server. Path routes need a SPA fallback (see `nginx.conf`). Query pairs such as `#/h2h?opponent=bot&bot=minimax&time=2+1` are applied to the lobby.

## Server-hosted games (`/game/<id>`)

With an API URL configured, `/game/<id>` loads a real game from `apa-kan-server`; without one it stays a local seeded match.

The server is a small ledger: **views for reads, transactions for writes.** Every change (game create, join, reveal, move, resign, cancel; account register, key link/revoke, recovery email and email recovery; admin role grants) is one signed `apa-kan-tx` `SignedTx` posted to `POST /v1/tx`; every read is a view. Design, envelope schema, and the p2p plan: [`apa-kan/ledger/DESIGN.md`](../../apa-kan/ledger/DESIGN.md).

- **`apa-kan-tx`**: the envelope `{ body: { domain, chain, stream, seq, prev, signer, signer_vk, payload }, sig }`, signed with the account crate's ML-DSA-65 scheme, and the deterministic state machines for `game/<id>`, `account/<id>`, and `admin/<topic>` (today `admin/roles`).
- **`apa-kan-ledger`**: append-only, hash-linked log per stream (`game/<id>`, `account/<id>`, `admin/roles`), CAS on `(seq, prev)`; memory, SQLite, or Postgres (`APAKAN_LEDGER_URL`).
- **`apa-kan-view`**: `HostedGameView` (phase, stream head, seat claims, and the `GameView` with board, legal actions, and a replayable `GameRecord`), `AccountView`, `RolesView`.

| Route | Does |
|---|---|
| `GET /v1/ledger` | `{ domain, chain, backend, operator }` for signing |
| `POST /v1/tx` | Apply one signed transaction: `200 { receipt, view }`, or a typed error: `400 bad_envelope / wrong_chain`, `401 bad_signature / key_not_authorized`, `403 unauthorized`, `409 stale_seq / prev_mismatch / wrong_phase / not_your_turn / game_over / rejected / too_early`, `422 illegal / bad_reveal`, `503 host` |
| `GET /v1/games/<id>` | `HostedGameView` |
| `GET /v1/games/<id>/txs?from=n` | Committed signed transactions from `n` |
| `GET /v1/accounts/<id>` | `AccountView` + tiles and rating |
| `GET /v1/accounts/<id>/keys` | The account's keys and their status |
| `POST /v1/accounts/<id>/passkeys/<credential>` | Read the passkey-wrapped seed; body `{ access_key }` (PRF-derived), 403 on a wrong key |
| `GET /v1/admin/roles` | Administrator-only compatibility view of roles |
| `GET /v1/admin/access` | Administrators and delegators can read visible grants and the current signing head, with optional `?account=<id>` lookup |
| `GET /v1/auth/me` | Current capabilities for an authenticated account |

Set `APAKAN_CHAIN_ID` per deployment so transactions can't be replayed across hosts, and `APAKAN_OPERATOR_SEED` (64 hex) to a stable secret: the operator signs email-recovery challenges and must not change for a chain. `APAKAN_RECOVERY_COOLDOWN_SECS` (default 86400) and `APAKAN_RECOVERY_CHALLENGE_TIMEOUT_SECS` (default 900) set the recovery retry cooldown and how long an unchallenged request lives; like the operator, keep them fixed for a chain. CORS allows any origin (auth is in the signed body, never cookies); set `APAKAN_CORS_ORIGINS=https://play.example` to restrict it.

Client flow: the client keeps an ML-DSA account key (seed in `localStorage` `apakan.key.v1` on web, `APAKAN_KEY_FILE` on desktop); unregistered, it is a self-certifying guest account. Settings can protect it with a passkey (WebAuthn PRF wraps the seed into IndexedDB and, with a server, `account.set_passkey_backup`), restore it on another device from the synced passkey, or show/restore a 24-word recovery phrase (desktop: `APAKAN_RECOVERY_PHRASE`); see `apa-kan/ledger/DESIGN.md`, "Protecting the account key". Head-to-Head → Opponent **Online (invite link)** → Play signs `game.create` (seat 1, committing to a per-game deal salt derived from the device seed) and copies `#/game/<id>` to the clipboard (also logged to the console). Opening that link on another device signs `game.join` for the open seat; the creator's client then signs `game.reveal` automatically, which fixes the deal from the salt and the join transaction, and play starts (see `apa-kan/ledger/DESIGN.md`, "Deal seed: commit-reveal"). If both seats are taken you spectate. Each local move is a signed `game.move` against the last stream head; while the other seat moves the client polls the view every 1.5 s and replays new actions. A rejected transaction reloads the authoritative view.

Web and desktop use `ehttp` (browser `fetch` / a background thread). Android and iOS keep the offline stub until their wrappers pick an HTTP client.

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
