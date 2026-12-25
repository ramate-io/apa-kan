# Recovery mail

## Isolated local validation

Run from the repository root. Use synthetic profiles and mailboxes only. The tests exercise a local file sink, a loopback HTTP server for Resend retry and idempotency, a fake clock and a disposable private directory. No provider key is needed.

```sh
cargo test -p apa-kan-server --lib email
umask 077
sandbox="$(mktemp -d)"
export APA_KAN_DATABASE_URL="sqlite:$sandbox/store.db"
export APAKAN_LEDGER_URL="sqlite:$sandbox/ledger.db"
export APAKAN_OPERATOR_SEED_FILE="$sandbox/operator"
export APAKAN_MAIL_DB="$sandbox/mail.db"
export APAKAN_MAIL_SECRET="$(openssl rand -hex 32)"
export APAKAN_MAILBOX="$sandbox/inbox"
export APAKAN_MAIL_MODE=file
PORT=3901 cargo run -p apa-kan-server
```

Use the player client pointed at `http://localhost:3901`. Add an address ending in `@example.invalid`. Each private inbox JSON file has a recipient, event and optional eight-digit code. Open the file locally and transfer the code directly to the form. Keep the directory outside web roots and out of logs, screenshots, traces, CI artifacts and version control. Preserve the same environment for restart tests. Dispose of the entire directory after testing.

## Hosted rollout

Run the existing pre-migration job before enabling mail. Step `005_private_mail` creates the private contact directory, verification requests and recovery candidates in the environment’s PostgreSQL database. It revokes access from `PUBLIC`. The API and migration job use the existing application database role, so administrators of that role and database backups can access addresses. Restrict database exports and logs accordingly. Do not include the private tables in analytics.

1. Verify `mail.ododo.org` under [Resend Domains](https://resend.com/docs/dashboard/domains/introduction), including SPF and DKIM. Configure DMARC and turn tracking off. Set `APAKAN_MAIL_FROM=accounts@mail.ododo.org`. The adapter requires a bare address and rejects the Resend test domain. Resend checks domain verification during submission.
2. Issue an environment-specific [sending-only API key](https://resend.com/docs/dashboard/api-keys/introduction) scoped to the verified domain. Supply the raw key in `/var/run/ododo/resend-key/value` and a separately generated random 32-byte value encoded as 64 hex characters in `/var/run/ododo/mail-secret/value`. Mount pinned Secret Manager versions for the API only. Avoid trailing newlines. Never put the values in a plan, image, log or support message.
3. Set `ODODO_HOSTED_MAIL=resend` on Cloud Run or `APAKAN_MAIL_MODE=resend` locally. The adapter uses `APA_KAN_DATABASE_URL` and a dedicated two-connection pool. Cloud Run refuses file delivery and SQLite mail storage. Hosted credentials always come from the mounts. For local use the equivalent private environment variables are `APAKAN_RESEND_KEY` and `APAKAN_MAIL_SECRET`. A local SQLite host also needs `APAKAN_MAIL_DB`.
4. Enforce HTTPS and narrow CORS. Disable body logging. Restrict log and provider retention. Request limits are 12 per address, 24 per key and 100 per TCP peer per rolling hour. The peer behind a reverse proxy is the proxy itself. Apply edge abuse limits before proxying and assess capacity. Untrusted forwarded headers are ignored.
5. Check the sender, rejection handling, bounce alerts and delivery latency using an authorized operator inbox. Only code entry proves receipt. Never share verification codes. The test fixture for `migrations::tests::scratch_database` exercises two PostgreSQL pools, concurrent enrollment, code consumption, restart, recovery and eligibility notices using a local file sink. Set `ODODO_TEST_URL` only to a fresh disposable PostgreSQL database with pgvector. The test intentionally alters its migration history.

Back up the private tables together with the ledger and preserve the operator identity. Test restoring them together. A lost address directory cannot be reconstructed from opaque ledger references. A failed cross-store operation may leave an inert private row. Only a matching committed reference confers recovery rights.

## Availability and rotation

An unset or `disabled` mode turns enrollment and new email claims off. Previously confirmed claims and their deadlines remain on the ledger. Invalid configuration fails startup when mail is enabled. No provider request is needed at startup, so a Resend outage leaves sign-in and play available. The adapter refuses redirects, sends plain text without links and retries network, throttling and server failures with a stable [Resend idempotency key](https://resend.com/docs/dashboard/emails/idempotency-keys).

To rotate a provider key, issue a replacement, deploy a newly pinned version, verify delivery and then revoke the old key. Rotating the private challenge secret invalidates unverified codes. Pause new mail, switch all serving revisions to the new version together and require fresh requests. Keep the chain operator seed stable. When reverting application code, leave the additive private tables intact and disable recovery if the previous version cannot read them.

## Flow and failure handling

An active signer requests enrollment using a signed off-ledger intent, which binds the normalized address and current head. ASCII addresses are trimmed and lowercased. Alias punctuation is preserved. The server sends one eight-digit code, allowing five guesses and ten minutes. A resend after 60 seconds invalidates the previous challenge for that operation, address and key. The private database retains requests for one hour for throttling. Cleanup runs during new requests and notification checks. Replay, mismatched keys, operation changes and expired claims fail closed.

Recovery initiation returns the same shape for unknown and enrolled addresses. Delivery runs separately. PostgreSQL deployments retain the request for three seconds regardless of address membership so the delivery worker can start before Cloud Run suspends idle CPU. If delivery is interrupted, request a new code after the resend delay. Only a successful code check reveals matching account IDs. When several qualify, the player must choose one. The matching pending key signs the final intent. The operator then commits an attestation and starts the 72-hour delay. Restarting during that delay requires no new code. A crash between consuming a verified request and committing its intent can require a fresh challenge. Reconcile the account view before retrying.

Legacy addresses require fresh verification. An old address remains effective until a verified replacement commits. Replacement imposes a further 24-hour hold before a new claim can start. Removing and immediately re-adding an address cannot bypass that hold. A live recovery must first be cancelled. Existing devices see account state on refresh. The server sends security notices for address changes, recovery requests, eligibility, approval, cancellation and completion. Active instances check eligibility each minute against the live claim. Idle instances may defer notices until traffic resumes. Notices are best effort and do not gate ledger correctness. A crash immediately after commit can interrupt delivery or scheduling.

During an incident, monitor sanitized failure counts, queue age, provider status, rejections, sender DNS and private database availability. Disable new mail requests if necessary. Preserve the chain, database and pending claims. Rotate compromised provider credentials, validate privately, and re-enable after successful checks. Never solicit codes, emails in public support channels, recovery words or private keys. Players can retry through the app or use another authorized device.
