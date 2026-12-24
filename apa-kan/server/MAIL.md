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

## Operator settings

An unset or `disabled` mail mode turns enrollment and new email claims off. The account status API reports this. Missing required configuration fails startup. Delivery to a particular address can still fail after startup. A disabled mail service leaves previously confirmed claims and their deadlines on the ledger.

For production, set `APAKAN_MAIL_MODE=resend` only after these checks.

- Configure a verified sender domain with SPF and DKIM, DMARC policy, a bare `APAKAN_MAIL_FROM` address and a send-only `APAKAN_RESEND_KEY` supplied by a secret manager. Allow HTTPS to `api.resend.com`. The adapter refuses redirects, sends plain text without links and retries network, throttling and server failures with a stable [Resend idempotency key](https://resend.com/docs/dashboard/emails/idempotency-keys). A successful provider response means accepted for delivery. Only entering the code proves inbox access.
- Supply `APAKAN_MAIL_SECRET` as an independent random 32-byte secret in hex. Protect it separately from the database. Rotation invalidates outstanding unverified codes. Keep the chain's operator seed stable.
- Set `APAKAN_MAIL_DB` to a dedicated, durable SQLite file per chain in an owner-only directory on encrypted storage. It holds private addresses, peer IPs, challenge HMACs and notification scheduling data. This implementation supports **one API host** even if the ledger uses PostgreSQL. Back up this database with the operator identity and ledger, test restoring all three together, and restrict access. A missing directory of addresses cannot be reconstructed from opaque ledger references. A failed cross-store operation may leave an inert private row. Only a matching committed reference confers recovery rights.
- Enforce HTTPS and narrow CORS, disable body logging and provider tracking, and restrict log and provider retention. Request limits are 12 per address, 24 per key and 100 per TCP peer per rolling hour. Behind a reverse proxy that peer is the proxy itself. Apply edge rate limits before proxying and assess capacity before launch. Untrusted forwarded headers are ignored.
- Before launch use a provider sandbox or an operator-owned test inbox to check sender verification, rejection handling, bounce alerts and delivery latency. The local loopback test cannot establish external deliverability.

## Flow and failure handling

An active signer requests enrollment using a signed off-ledger intent, which binds the normalized address and current head. ASCII addresses are trimmed and lowercased. Alias punctuation is preserved. The server sends one eight-digit code, allowing five guesses and ten minutes. A resend after 60 seconds invalidates the previous challenge for that operation, address and key. The private database retains request records for one hour for throttling. Replay, mismatched keys, operation changes and expired claims fail closed.

Recovery initiation returns the same shape for unknown and enrolled addresses. Delivery runs separately. Only a successful code check reveals matching account IDs. When several qualify, the player must choose one. The matching pending key signs the final intent. The operator then commits an attestation and starts the 72-hour delay. Restarting during that delay requires no new code. A crash between consuming a verified request and committing its intent can require a fresh challenge. Reconcile the account view before retrying.

Legacy addresses require fresh verification. An old address remains effective until a verified replacement commits. Replacement imposes a further 24-hour hold before a new claim can start. Removing and immediately re-adding an address cannot bypass that hold. A live recovery must first be cancelled. Existing devices see account state on refresh. The server sends security notices for address changes, recovery requests, eligibility, approval, cancellation and completion. Eligibility is checked every minute against the live claim. Notices are best effort and do not gate ledger correctness. A crash immediately after commit can interrupt delivery or scheduling.

During an incident, monitor sanitized failure counts, queue age, provider status, rejections, sender DNS and private database availability. Disable new mail requests if necessary. Preserve the chain, database and pending claims. Rotate compromised provider credentials, validate privately, and re-enable after successful checks. Never solicit codes, emails in public support channels, recovery words or private keys. Players can retry through the app or use another authorized device.
