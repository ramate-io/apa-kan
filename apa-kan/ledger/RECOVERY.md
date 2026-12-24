# Verified recovery for web accounts

## Launch policy

A verified recovery address authorizes a request to replace the signing keys.
The host waits 72 hours after accepting the verified, signed claim. A current
signer can reject the request or link that claimant immediately, preserving
all active keys. The claimant can also abandon the request. After the delay
the original claimant must explicitly sign the final replacement. The host
never activates a key on a timer.

Keep the claiming browser's site data until the process finishes. Losing the
pending key requires cancellation by an active signer or waiting for expiry,
then a fresh claim and verification. A claim expires exactly seven days
after eligibility. An expired claim may stay visible until it is dismissed
or superseded. It cannot finish or be approved.

## Signed transcript

The domain, account stream, chain, sequence and previous hash remain the
ones described in [DESIGN.md](DESIGN.md). These are the transaction types
in a synthetic transcript with one account, active key A, and claimant B.

| Sequence | Type | Signers and effect |
| --- | --- | --- |
| 0 | `account.register` | A opens the account. |
| 1 | `account.verified_email_v2` | Operator attests to ownership of the inbox and A's signed enrollment intent. The stream holds an opaque reference. |
| 2 | `account.verified_recovery_v2` | Operator attests to verified inbox access for that reference and B's signed recovery intent at host time T. B cannot play for this account. |
| 3 | `account.recovery_approve_v2` | A authorizes B immediately. A and existing backups remain active. |
| 3, alternative | `account.recovery_cancel_v2` | A rejects or B abandons. B receives no authority. |
| 3, alternative | `account.recovery_finish_v2` | B completes at or after T + 259200 seconds and before T + 864000 seconds. Prior keys are revoked and all old backups are dropped. |

The last three outcomes each sign the exact pending public key. Only one
can commit for a given head. A different head requires a new signature.
The claim consumes no key slot until activation. The account ID, rating,
inventory and history survive every outcome. Game admission consults the
account fold. Revocation also disables gated fetches for that signer's
backups. Previously downloaded ciphertext, seeds and old preview material
cannot be recalled. Live transport implementations must separately
invalidate cached authority and rotate ephemeral keys when a key changes.

The private mail service verifies the short code outside the ledger.
`account.email_intent` is signed separately for its operation and request.
It cannot be submitted as a standalone transaction. The operator includes
the player's signature, public key and non-secret request identifier.
Replay reconstructs the intent with the same stream and head and verifies
both signatures. Current authorization and email reference are checked
inside the fold. Counter-signatures require a trusted operator, a stable
operator key and an accurate host clock. Replay derives eligibility from
signed T. As with the previous ledger, replay trusts the host's admission
clock for the moment of completion.

A replacement address has a 24-hour hold before it can start recovery.
Removal also sets that hold, so immediate re-enrollment cannot bypass it.
An active signer must cancel any unexpired recovery before changing the
address. A new address has a new opaque reference and stale requests for
the former reference fail.

## Transition and rollback

1. Stop legacy writers across all hosts. Back up the ledger, its operator
   key and chain configuration, and the private mail database together.
   Keep legacy replay timing settings unchanged.
2. Verify historic signatures before enabling writes. The host rejects new
   legacy email changes, requests, challenges, confirmations and finishes,
   including every 24-hour email-link route. Existing address strings show
   as on file but unverified. They need explicit verified enrollment.
3. An active key may cancel a legacy in-flight claim with the original
   `account.recovery_cancel`. Its original retry cooldown still applies.
   A legacy claim with no surviving signer requires individual review
   before cutover. The new host cannot safely infer verification from an old
   record or complete such a claim. Do not edit the ledger to force it.
4. After any v2 event commits, older binaries cannot replay that stream.
   Stop writes and roll forward with a compatible binary. Restoring the
   coordinated pre-cutover backup would discard subsequent authorizations
   and revocations and requires a separate reconciliation decision.

## Checks

Run from the workspace root. These use synthetic identities and local test
fixtures only.

```sh
cargo test --locked -p apa-kan-tx
cargo test --locked -p apa-kan-server --test e2e_accounts
cargo test --locked -p apa-kan-server --lib recovery_tests
```

The transaction suite replays legacy account transactions. The HTTP suite
checks legacy submission denial. The host tests simulate a fresh host over
the same ledger and check expiry, cancellation, eligibility down to one
second, concurrent decisions and revoked backups.
