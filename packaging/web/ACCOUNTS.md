# Ododo player accounts · review and launch checks

**Decision** — Review the integration as a unit. Hold production until the compatibility transition, durable private mail storage and physical device checks below are resolved. No deployment, real migration or external email was performed.

The assignment referenced `bce6b5439a642f493615f76e0d040674cd6f7711`. Work started on `9b79bed7a8adeba495d78ba13f30861a514ffe2b`. The integrated tree includes Ododo branding and managed startup from `40b9ae492781da5e93177efa12a4027e85073d1a`, followed by the multiplayer release `329b205b6e8c17ac117a62ad44925d9130378cfb`. The player screens and first full browser matrix were captured on the application tree in `03d8bd4c0f091076c89b4cdb6a31a15d773e4f47`. The final application revision for multiplayer retesting is `3be05c8215598481a90c1b6caa4ceb690d679f34`. Public branding follows that revision. Account IDs, credential handles, Rust packages, environment variables and signing domains retain their established encodings.

## What the player controls

| Choice | Effect |
| --- | --- |
| Create | An optional display name labels a locally generated ML-DSA-65 key. The browser verifies an encrypted save before registering it. Local-only access risks permanent loss on eviction. |
| Restore | A compatible passkey retrieves gated ciphertext. The 24 words or a private export work independently. A linked key needs its account ID with the words. Every copy shares revocation. |
| Link | Scan the QR or open the link, compare both fingerprints, approve on the active browser and confirm the account on the new one. Each key can be revoked independently. Links expire in ten minutes or on host restart. |
| Recover | Verify the optional inbox and keep the claiming browser. An active key can cancel or add this new key now. Otherwise finish explicitly after 72 hours to replace all old keys and backups. The request expires seven days after eligibility. |
| Manage | Forgetting deletes the local store. Removing a backup leaves the signing key and provider credential in place. Revocation disables the signing key everywhere. The final active key is protected. |

Native HTML controls handle account interactions before Bevy starts and over the inert game when settings reopen. The separate [WASM module](../../apa-kan/web-account/src/lib.rs) reuses the Rust signing, passkey and recovery crates. The game takes one checked signer through a one-shot handoff. A pending key never enters play. Switching signers reloads the game. The host checks current authority on transactions and bearer sessions. The separate admin login still needs its own grant.

See [storage and migration](IDENTITY.md), [signed recovery and historical replay](../../apa-kan/ledger/RECOVERY.md), [ledger design](../../apa-kan/ledger/DESIGN.md) and [private mail operations](../../apa-kan/server/MAIL.md).

## Screens from the running browser

Chromium at 1360 × 900 and 390 × 844 CSS pixels. Taller forms are extended vertically to show the entire scrollable content. All accounts are synthetic. The two solid blocks cover the live QR and claim URL. Code fields are empty and no private export is pictured.

| State | Desktop | Mobile width |
| --- | --- | --- |
| First visit | [Desktop](accounts/entry-desktop.png) | [Mobile](accounts/entry-mobile.png) |
| Create | [Desktop](accounts/create-desktop.png) | [Mobile](accounts/create-mobile.png) |
| Choose a backup | [Desktop](accounts/backup-desktop.png) | [Mobile](accounts/backup-mobile.png) |
| Claim | [Desktop](accounts/claim-desktop.png) | [Mobile](accounts/claim-mobile.png) |
| Restore by passkey | [Desktop](accounts/restore-desktop.png) | [Mobile](accounts/restore-mobile.png) |
| Link | [Desktop](accounts/link-desktop.png) | [Mobile](accounts/link-mobile.png) |
| Approve a device | [Desktop](accounts/approval-desktop.png) | [Mobile](accounts/approval-mobile.png) |
| Enroll email | [Desktop](accounts/email-desktop.png) | [Mobile](accounts/email-mobile.png) |
| Enter code | [Desktop](accounts/code-desktop.png) | [Mobile](accounts/code-mobile.png) |
| Pending recovery | [Desktop](accounts/pending-desktop.png) | [Mobile](accounts/pending-mobile.png) |
| Manage keys | [Desktop](accounts/settings-desktop.png) | [Mobile](accounts/settings-mobile.png) |
| Invalid code | [Desktop](accounts/error-desktop.png) | [Mobile](accounts/error-mobile.png) |

## Evidence and limits

| Environment | Observed coverage |
| --- | --- |
| Chromium 159.0.8154.6 on Linux | Real headless engine. Account flows, encrypted storage, migration, restart, signed API actions and separate WebGL canvas exercise. |
| Firefox 159.0 and WebKit 27.2 on Linux | Real headless engines. Create, reload, both kinds of words, linked import, QR approval, revocation, expired and wrong codes, immediate and delayed recovery, restarted browser profile and host. No provider claims. |
| Chromium virtual CTAP2.1 | Discoverable PRF credential, assertion-only PRF simulation, no PRF, cancellation, failed upload and retry with one credential, automatic return, opt-in lock, protected migration with and without marker, cleared site data, second credential, removal and missing backup. |
| Separate fresh profile | The CDP credential import did not carry the original PRF secret. Cleared-site restoration retained the virtual authenticator. The separate synchronization test uses a synthetic provider with identical PRF results on two profiles. |
| iOS Safari, Android Chrome, iCloud Keychain, Google Password Manager, hardware keys | Untested. No physical device, biometric ceremony or real provider sync. Phone screenshots are layout checks. |
| Rust and services | Native desktop and native test targets checked. Account WASM built in release mode, local Bevy WASM in development mode. Local memory and SQLite tests, synthetic signed history and loopback Resend adapter. No live PostgreSQL, external deliverability, release-optimized game or production origin test locally. |

[Account acceptance](smoke/accounts.mjs) serves the actual account UI and WASM. Its disposable host uses a private file inbox, a controlled clock, a persistent SQLite ledger and a fixed test-only mail secret. The test replaces the canvas entry module at the handoff. [Signed move checks](smoke/move.mjs) create a fresh game, join, reveal and commit a legal action against the real server, checking the envelope signer, account ID, all 15 starter instance IDs and rating. This repeats after creation, return, restore, linking, immediate approval and replacement. The separate [canvas smoke](smoke/smoke.mjs) drives the game itself. Before the multiplayer update, Chromium opened the invite through creation, observed two moves across contexts and reconnected the guest with the same position and ledger head. An additional canvas check opened Account settings from the game and returned to play. The existing frame watchdog woke the development build five times on software WebGL.

- The QR decoder reads the rendered pixels. Both signers work under the same account. Revoking the linked key disables both its copies, rejects its export and leaves the original usable. Rejection and invitation expiry are terminal.
- The pending browser gives offline play an empty handoff. After process restarts, the finish button is absent at 259199 seconds and succeeds at 259200. Both old signers lose access. The live HTTP and WebSocket test `revocation_disconnects_an_authenticated_signaling_session` pairs two seats, revokes a key and checks disconnection and peer notification. The Rust tests reject early signatures, race approval, cancellation and finish, and check revoked backup lookup and bearer-session invalidation.
- [Storage tests](smoke/identity.mjs) check a non-extractable AES-GCM key, blocked IndexedDB, denied persistent storage, two creators, a lost registration response, interrupted migration and legacy lock retention. Guards examine requests, Web Storage and console arguments for synthetic seed, words and PRF output. Do not enable traces, HARs or video. Only the verification endpoint takes the code. Never publish inbox files or fixture data.
- The transaction test `email_recovery_with_operator_challenge_and_cooldown` replays a signed legacy recovery transcript to the same state. HTTP tests reject new legacy enrollment and recovery. The host also replays the fixed historical game fixture. Local Rust test output includes a PostgreSQL scratch test that exits early without its opt-in URL.
- Private mail tests cover five attempts, ten-minute expiry, leading zeros, 60-second resend throttling, stale challenges, replacement, removal, multiple accounts, transport failure and idempotent retries. The operator commits verified intent at host time. Never rely on a browser clock for authorization.

## Reproduce locally

Use Rust 1.95, the Cargo.lock version of wasm-bindgen-cli, Node 22+ and Playwright’s Linux libraries. Run at the workspace root. The acceptance script creates its own temporary test bundle and erases it on exit. Run engines sequentially on loopback ports 3298 and 3299.

```sh
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --locked --version 0.2.129
cargo fmt --all -- --check
cargo test --locked -p apa-kan-server -p apa-kan-tx -p apa-kan-account -p apa-kan-ledger
cargo clippy --locked -p apa-kan-ledger -p apa-kan-tx --all-features --all-targets --no-deps -- -D warnings
cargo check --locked -p apa-kan --features desktop --tests
cargo check --locked -p apa-kan-admin --example verify_login
(cd deploy/gcp && python3 -m unittest test_rollout)
(cd packaging/web/smoke && npm ci && npx playwright install --with-deps chromium firefox webkit)
ACCOUNT_SHOTS=packaging/web/accounts packaging/scripts/test-accounts.sh
ENGINE=firefox packaging/scripts/test-accounts.sh
ENGINE=webkit packaging/scripts/test-accounts.sh
```

For local manual mail follow [the file sink instructions](../../apa-kan/server/MAIL.md#isolated-local-validation) with an `@example.invalid` address. Use the same test server and keep the browser origin stable.

```sh
APAKAN_API_URL=http://localhost:3901 packaging/scripts/build-web.sh
packaging/scripts/serve-web.sh
```

For the release build and hosted canvas test, use the following in a clean shell without any mail or database settings. Kestrel configures its own test server.

```sh
packaging/scripts/build-web.sh
cargo run --release --locked -p apa-kan-smoke -- --hosted --out smoke-out
```

Local canvas testing used the following development build and standalone fixture. The first run reused the acceptance bindings. The multiplayer build includes the signing worker and production account bindings. These exclude the test-only signer. Run the fixture and static server in separate terminals, then run the browser commands from the repository root. Use disposable files only.

```sh
export CARGO_PROFILE_DEV_DEBUG=0
cargo build --locked -p apa-kan --bin apa-kan --bin apa-kan-sign --target wasm32-unknown-unknown
cargo build --locked -p apa-kan-web-account --release --target wasm32-unknown-unknown
cargo build --locked -p apa-kan-server --example account_fixture
mkdir -p dist/web
cp -R apa-kan/game/assets apa-kan/game/web/account dist/web/
wasm-bindgen target/wasm32-unknown-unknown/debug/apa-kan.wasm --target web --no-typescript --out-dir dist/web --out-name apa-kan
wasm-bindgen target/wasm32-unknown-unknown/debug/apa-kan-sign.wasm --target web --no-typescript --out-dir dist/web --out-name apa-kan-sign
cp apa-kan/game/web/sign-worker.js dist/web/
wasm-bindgen target/wasm32-unknown-unknown/release/apa_kan_web_account.wasm --target web --no-typescript --out-dir dist/web/account --out-name bindings
APAKAN_API_URL=http://127.0.0.1:3399 packaging/scripts/configure-web-host.sh apa-kan/game/web/index.html dist/web/index.html
fixture="$PWD/target/debug/examples/account_fixture"
(cd "$(mktemp -d)" && date +%s > now && FIXTURE_PORT=3399 "$fixture")
python3 -m http.server 3198 --directory dist/web --bind 127.0.0.1
SMOKE_URL=http://localhost:3198 SMOKE_HOSTED=1 SMOKE_ONLY_HOSTED=1 node packaging/web/smoke/smoke.mjs
SMOKE_URL=http://localhost:3198 node packaging/web/smoke/smoke.mjs
```

## Cutover decision

1. Use the [operator handoff](../../deploy/gcp/HANDOFF.md) domains. Production assumes `https://ododo.org`, RP ID `ododo.org`, API `https://api.ododo.org`. Staging uses `https://staging.ododo.org` and RP ID `staging.ododo.org`. Pin one canonical hostname, HTTPS, restrictive CORS and trusted script delivery. Changing origin strands IndexedDB. Changing RP ID can strand passkeys. Validate provider creation, assertion, sync, cancellation, clipboard, autofill, keyboard and storage eviction on real devices before launch.
2. Keep mail disabled until a verified sender, secret management, alerts, trusted clock, edge abuse limits and durable private storage are ready. The Resend adapter needs `APAKAN_MAIL_FROM`, `APAKAN_RESEND_KEY`, `APAKAN_MAIL_SECRET`, `APAKAN_MAIL_DB` and `APAKAN_MAIL_MODE=resend`. This version assumes one API host. Cloud Run local files are ephemeral. Provision durable storage or a managed private database adapter and a shared rendezvous before scaling out. Check actual delivery only in a separately authorized provider sandbox.
3. Preserve operator, chain ID, timing configuration, ledger, projection and private database as one recovery set. Inventory legacy claims, resolve stranded cases, stop old writers, verify signed replay on a disposable copy and test a compatible rollback. Rules version 3 includes the account changes from version 2 and Developed play. The health declaration uses game projection 4 and bench draft reader 2 for personal starter games. Account views retain version 1. Upgrade every ledger reader before accepting `game.create_starter_v1` and keep that reader on rollback. The delivery gate blocks automatic selection from either previous rules version. Plan an explicit reviewed cutover with operators before merging for release. Retire stale tabs and cached clients. Existing addresses need fresh verification.
4. Stage the compatible server and shell together. Check fresh registration, legacy migration, restore, moves, revocation and notification delivery on test accounts. Monitor failed reads, denied storage, delivery failures and conflict rates without logging bodies. Same-origin script compromise can expose an unlocked key. Browser storage can be evicted. Previously copied signing material and old preview secrets cannot be recalled. Notifications are best effort. After a lost pending key, cancel from an active device or wait for expiry and verify again.
5. On incident stop writes and disable new mail. Keep confirmed claims and the current storage reader. Roll forward with a compatible binary after any v2 event. A coordinated pre-cutover restore discards later writes including revocations and requires separate reconciliation. Never start an old guest-generating client on migrated storage.
