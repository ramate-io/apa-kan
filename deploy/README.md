# Admin panel deploy

Kestrel (`ramate-io/kestrel`) is not user-ready yet, so local orchestration uses **process-compose** or **docker compose**.

## Docker

```bash
docker compose -f deploy/docker-compose.yml up --build
```

- Postgres + pgvector: `localhost:5432` (`apa` / `apa` / `apa_kan`)
- Server: `http://localhost:8080/health`
- Admin: `http://localhost:3000`

The local Compose example opts into first-login administration. Keep it on a trusted development machine.

## process-compose

```bash
process-compose -f deploy/process-compose.yaml up
```

Requires Docker for Postgres, and a Rust toolchain for the server/admin binaries.

## SQLite (no Postgres)

```bash
bash packaging/scripts/build-web.sh --admin-bindings-only
APA_KAN_DATABASE_URL=sqlite:./apa-kan.db APA_KAN_ALLOW_FIRST_ADMIN=1 cargo run -p apa-kan-server
ODODO_ENVIRONMENT=Local APA_KAN_SERVER_URL=http://127.0.0.1:8080 cargo run -p apa-kan-admin
```

SQLite uses brute-force cosine. Generation against a published version matches Postgres because both load the same snapshot into `assign_character`.

## Access in Ododo Admin

1. Open **Access → People → Invite a teammate** and copy the setup link. It points to the current environment and confers no authority. Share it through your usual channel.
2. An existing player selects **Continue with Ododo** in the same browser profile where the game is saved and confirms the account. The game signs a challenge on its own origin. If the game requires a passkey, use that passkey. For a new account, select **Create an Ododo account**, choose an optional public name and select **Generate recovery words**. Save the words privately and confirm account creation. Only the public account ID should be shared. No Google account or mailbox verification is involved.
3. Search People by display name or ID. Labels are optional, public and can be duplicated. The old generic admin label is unchanged. Confirm the full ID directly with the recipient. Select **Grant by public ID**, choose the narrowest role and scope, and review the expiry and delegation setting. Choose Administrator for full access. All active linked and recovered keys on that account inherit the grant.
4. Review and sign. The recipient signs in again. To withdraw access, open their People entry and review the affected grants before signing the revocation.

Manual recovery works only with an active key on an existing account. To register, choose **Create an Ododo account** and back up the freshly generated 24 words. A failed recovery never starts registration.

The admin panel defaults to **Save with a passkey** for manual sign-in and setup. Choose **Don’t save** for a temporary session. If passkey setup fails, select another option explicitly. Existing saved keys and game storage preferences are unchanged. **Remember on this device** uses a non-exportable browser encryption key. Anyone using that browser profile can sign in. **Save with a passkey** requires a compatible user-verified WebAuthn PRF credential to unlock the local encrypted copy. Sign out ends the current session. Choose **Forget** on the login screen to delete the saved copy. Neither mode replaces an independent backup. A synced passkey alone cannot restore this browser-local admin copy elsewhere.

All five roles can read characters and pass previews. The server checks additional permissions on each request, including requests from existing sessions.

| Role | Additional permissions |
| --- | --- |
| Administrator | Edit the full catalog, create characters, publish, inspect issued tiles and view all grants |
| Character curator | Create and edit characters, artwork and draft attributes |
| Character editor | Edit existing characters, either one named character or all characters |
| Publisher | Configure and publish the pass |
| Auditor | Inspect issued tiles |

Delegation starts off. Enabling it allows the holder to issue grants under that authority and revoke grants derived from it. A delegable administrator can manage all grants. A curator can delegate an editor role. A single parent must cover the new role, scope and expiration. Non-admin delegators see their own grants and descendants. **History** keeps signed changes, including inactive grants. Expiration is automatic. A date chosen in the panel includes that entire UTC day.

On **Review and sign**, check the full recipient ID and scope or the grants affected by a revocation. Removing a parent ends all its descendants. Separate grants survive. Enter the same key used for sign-in to sign the reviewed transaction. Each review is single use, lasts at most five minutes and becomes invalid when the access ledger changes. The browser signs locally. You can sign with the matching game account, a saved admin key, a passkey or a manually entered key. On a private device, opt in at login or review to keep signing unlocked in this Access tab for up to 15 minutes. Each change requires explicit confirmation. Lock now, sign out, reload or leave Access to end the window early. A server session alone cannot sign. The panel checks the signature and exact reviewed intent before submitting it to the API. Use HTTPS and disable request body logging. Keep operator keys out of the panel.

### Rollout and recovery

For managed deployments use the [PostgreSQL rehearsal and Access transition](gcp/README.md#signed-access-migration). The generic bootstrap options below do not override the managed owner and ledger checks.

1. Back up the account database, ledger, operator secret and chain ID together. Preserve `APAKAN_OPERATOR_SEED` or a durable, private `APAKAN_OPERATOR_SEED_FILE` across restarts. The default temporary file is for development. The ledger defaults to `APA_KAN_DATABASE_URL` unless `APAKAN_LEDGER_URL` is set. A fresh ledger loses revocation history.
2. Review old admin rows before upgrading. Upgrade server and admin together. Old signed administrator grants remain valid on replay. New changes use `admin.grant_privilege` and `admin.revoke_privilege` on the `admin/roles` stream. Old role write transactions are refused. Avoid rolling back to a server that cannot replay the new messages.
3. Set `APA_KAN_ADMIN_ACCOUNT` to a trusted public account ID for initial setup. A pinned account or legacy database administrator receives a delegable administrator grant on first verified login only if it has never held an administrator grant. A revoked or expired administrator is never restored by this path. First-login bootstrap defaults off. The local examples opt in for an empty roles stream only.
4. Verify the initial administrator in **People**. Establish a second independent administrator through the operator if needed. A grant under the first administrator depends on that administrator. If all administrators lose access, pin a fresh trusted account with no administrator history and restart, or have the operator sign a new parentless grant against the current ledger head. Remove temporary bootstrap settings after recovery.
5. Sessions and reviews live in memory. Run one instance of each service or route each session consistently. Restarting requires signing in again. When using a linked or recovered signing key, enter the original public account ID on the sign-in form.

## Admin appearance and browser checks

Set `ODODO_ENVIRONMENT` on the admin service to the environment name to display it in the header. Without this setting the header omits the label. The panel follows the operating system theme until you choose a theme in the header.

Run the following from the repository root to exercise the panel. The browser test starts both services with fresh local SQLite storage and three temporary accounts. It checks delegated edits, stale reviews, branch revocation and independent grants. It saves screenshots in `smoke-out` and shuts down both services. Use `CHROMIUM_PATH` to select an installed Chromium binary or install Playwright Chromium first.

```sh
cargo build --locked -p apa-kan-server -p apa-kan-admin
npm ci --prefix packaging/web/smoke
node packaging/web/smoke/admin.mjs
```
