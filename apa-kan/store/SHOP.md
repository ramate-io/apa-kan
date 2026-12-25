# Shop persistence and API

Every store call carries the server's trusted environment, mode and merchant as a single scope. Changing any part selects an independent catalog, order history and event inbox. Restore the original configuration to reconcile outstanding orders. Do not switch merchant identities to rotate an API key.

## Catalog

The existing bearer session must still have an active key and Administrator authority. The server checks both again after Stripe returns.

- `GET /v1/admin/packs` lists the exact bundled tile definitions and pack history. Missing Small, Medium and Large drafts are inserted once with no contents. The definition key is `core_tile_id`. An item resolves to a tile type, ordered attributes, character and character pass. The server copies a definition, never an issued instance.
- `POST /v1/admin/packs` takes `sku`, `expected`, `name`, `description`, `art`, `position`, `price`, `demo` and `items`. Each line contains only `core_tile_id` and `quantity`. Use expected version zero to create or clone into a new SKU. To save a previous revision as a new draft, submit its fields against the current version. USD prices are decimal strings from 0.50 through 999999.99. Each definition can appear once, up to 500 copies total.
- `POST /v1/admin/packs/{sku}/publish` and `/retire` take `expected` (current pack version) and `revision` (reviewed draft revision). Live publication also requires `confirm_live=true`. A conflict requires a fresh review. The revision changes when saving contents. The version changes with every transition.
- `GET /v1/shop/offers` reads only the active presentation saved with the catalog pointer. Artwork uses `GET /v1/shop/art/{character_id}`. A saved draft never changes this view.

Publishing first stores the candidate as publishing. The provider operation belongs to the same scope, SKU and revision across retries. Only an authorized compare-and-swap activates verified terms. If a call fails or the process stops, reload and review that revision again. A concurrent edit or retirement invalidates the earlier operation. The last successful revision remains available through a synchronization failure. A confirmed provider mismatch suspends an affected active revision until repaired.

## Orders

`ShopRepo::begin_order` locks the SKU and snapshots the reviewed terms, including the private mapping. The buyer and intent identify a single purchase. Each Session and payment can bind to only one order per scope. A durable event remains pending until processing succeeds. Stripe calls always occur outside database transactions.

`settle_order` runs under an order lock. A verified production payment issues new permanently frozen instances in the existing tile inventory. Each has an immutable `shop_bindings` row with order and line ordinal. Receipt, inventory and bindings commit together. Refunds and disputes mark the receipt for review and retain original copies. Sandbox and mock orders have separate receipt-only demo numbers and cannot create playable inventory. All offers currently promise collection display only.

The additive migration is `004_shop.sql`. Run the storage suite with `cargo test --locked -p apa-kan-store --all-features --test shop`. Set `ODODO_SHOP_TEST_URL` to a disposable PostgreSQL database with pgvector for the PostgreSQL case. The tests use fixture mappings and make no Stripe requests.
