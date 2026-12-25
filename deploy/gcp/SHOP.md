# Ododo Shop operations

Use [staging Admin](https://admin.staging.ododo.org/packs) for Stripe sandbox and [production Admin](https://admin.ododo.org/packs) for real sales. Only a currently active Administrator can manage a sale. A linked or recovered signing key inherits the account’s rights. The public shops are [staging](https://staging.ododo.org/?shop=offers) and [production](https://ododo.org/?shop=offers).

## Catalog

1. Open **Packs**. Choose **New pack**, **Duplicate** or **Edit draft**. Set the full USD pack price, display name, artwork and quantities. Inspect the expanded count and individual designs. Saving the draft makes no Stripe request. The three presets start with no contents.
2. Select **Review**. Verify environment, old and new price, contents, artwork, quantities and intended use. The current offer is a permanently account-bound collection. Purchased tiles cannot be traded or drafted. Never describe an advantage in matches. Confirm the exact revision and publish. Only the production confirmation permits real charges.
3. Reprice by editing the draft and publishing the change. Previous Checkout Sessions keep their original contents. **Retire** with confirmation to stop new purchases immediately. Existing paid orders still settle.
4. If publication fails, check the mode, permissions and provider status. Retry the same revision after restoring connectivity. The server reconciles deterministic Products and Prices before activation. Save a new revision after an out-of-band product change. Never substitute a Price in a pending order.

## Provider setup

Only use the existing Ramate LLC Stripe account and its designated sandbox. Keep account identities distinct. Never print keys or webhook bodies. No secret belongs in Git, build arguments, browser configuration, plans, state, screenshots or chat.

* Grant a restricted key in each mode read access for account, balance, charges and PaymentIntents, and write access for Products, Prices and Checkout Sessions. Use a separate key per environment. Never authorize payouts or refunds. Verify the exact key grants with non-charging requests. The provider pins the Stripe API to 2025-03-31.basil.
* Create a snapshot endpoint for the merchant’s own events in each environment. Use https://api.staging.ododo.org/v1/payments/stripe/webhook for sandbox and https://api.ododo.org/v1/payments/stripe/webhook for live. Subscribe to checkout.session.completed, checkout.session.async_payment_succeeded, checkout.session.async_payment_failed, checkout.session.expired, charge.refunded, charge.dispute.created, charge.dispute.updated, charge.dispute.closed, refund.created, refund.updated and refund.failed.
* Use the [reviewed infrastructure plan](README.md#infrastructure-changes) to create two empty Secret Manager resources per project and grant the matching server identity access. Add secret values as versions through Secret Manager. The restricted key goes into ododo-ENV-stripe-key and that endpoint’s signing secret into ododo-ENV-stripe-webhook. No whitespace. Only after verifying identities and versions, add the environment entry in payments.py and re-plan. The server validates the metadata project ID, service, chain, canonical origins, key type, merchant and payment mode. Failed validation disables purchases. Never use the live key to test.
* For rotation, create the replacement before revoking the previous key. Use Stripe’s overlap period when rolling a signing secret. Add a new Secret Manager version, update that pin only, plan, apply and verify the new revision is actually serving. Retry missed deliveries before retiring the old version. Do not change merchant identity during rotation.

## Recovery

Set the last value of the relevant enrollment to False, review and apply the plan and verify the serving revision with GET /v1/shop/offers. For an urgent stop, retire individual offers immediately in Admin. Existing Checkout Sessions may still complete. Keep the original provider, endpoint and secrets available. A serving revision pinned by the delivery workflow may require an explicit traffic switch to the new configuration revision. Check the image digest against release history before switching.

Webhook retries, a buyer opening the private receipt and server reconciliation all use authenticated Stripe reads. Server reconciliation runs on startup and every five minutes while the instance has CPU. Cloud Run can suspend idle instances. In Workbench, inspect event delivery by identifier and resend a failed event to the original destination. An immutable purchase receipt and the issued copies commit together. For disputes or refunds inspect the review state and provider charge. Do not delete or reissue goods manually. See [the store contract](../../apa-kan/store/SHOP.md).

## Developed migration

Before cutover, run the locked tests, then run check_developed.py from this directory for each environment after building the migration binary. Preserve the existing operator and chain. Investigate every pending recovery, unclaimed projection, unexpected administrator or old email. Make and verify fresh backups. This release defers hosted passkey enrollment and keeps email recovery off pending provider validation. Recovery phrases and device linking remain available.

The first v1 to Developed upgrade requires manual staging dispatch on main with all services, the exact reviewed main SHA, operation stage and cutover developed. Automatic staging remains held. The job checks every account and replays all games before moving traffic. The new API must serve before the new web client can write the personal starter format. Retry interrupted upgrades with the identical commit and recorded images. Once new signed transactions are possible, use a compatible forward repair only. Publishing the exact verified release requests protected promotion. The production environment still requires review.

For a running Shop, pause new sales and reconcile paid orders before any compatible rollback. Keep all additive tables and the reader for signed Access, accounts, rules 3, starter projection 4 and draft reader 2. Never restore a pre-Shop build with open payment obligations. Verify the post-migration replay, hosted game, anonymous denial, webhook rejection and offer mode in each environment.
