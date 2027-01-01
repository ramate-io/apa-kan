# Shop persistence and API

Every store call carries the server's trusted environment, mode and merchant as a single scope. Changing any part selects an independent catalog, order history and event inbox. Restore the original configuration to reconcile outstanding orders. Do not switch merchant identities to rotate an API key.

## Catalog

The existing bearer session must still have an active key and Administrator authority. The server checks both again after Stripe returns.

- `GET /v1/admin/packs` lists the exact bundled tile definitions and pack history. Missing Small, Medium and Large drafts are inserted once with no contents. The definition key is `core_tile_id`. An item resolves to a tile type, ordered attributes, character and character pass. The server copies a definition, never an issued instance.
- `POST /v1/admin/packs` takes `sku`, `expected`, `name`, `description`, `art`, `position`, `price`, `demo`, `draw_count` and `items`. Set `draw_count` to 1 through 27 and `items` to `[]`. The server freezes the entire eligible design pool with this revision. Each design appears once with quantity one. There must be at least two distinct designs. Editors cannot assign weights or supply a custom pool. Use expected version zero to create or clone into a new SKU. To save a previous revision as a new draft, submit its fields against the current version. USD prices are decimal strings from 0.50 through 999999.99.
- Only mock mode allows new fixed packs without `draw_count`. Their `items` contain `core_tile_id` and `quantity`, with at most 500 total copies. Existing fixed purchases keep their original quantities and order.
- `POST /v1/admin/packs/{sku}/publish` and `/retire` take `expected` (current pack version) and `revision` (reviewed draft revision). Live publication also requires `confirm_live=true`. A conflict requires a fresh review. The revision changes when saving contents. The version changes with every transition.
- `GET /v1/shop/offers` reads only the active presentation saved with the catalog pointer. Artwork uses `GET /v1/shop/art/{character_id}`. A saved draft never changes this view.

Publishing first stores the candidate as publishing. The provider operation belongs to the same scope, SKU and revision across retries. Only an authorized compare-and-swap activates verified terms. If a call fails or the process stops, reload and review that revision again. A concurrent edit or retirement invalidates the earlier operation. The last successful revision remains available through a synchronization failure. A confirmed provider mismatch suspends an affected active revision until repaired.

## Orders

`ShopRepo::begin_order` locks the SKU and snapshots the reviewed terms, including the private mapping. The buyer and intent identify a single purchase. Each Session and payment can bind to only one order per scope. A durable event remains pending until processing succeeds. Stripe calls always occur outside database transactions.

Only a verified paid settlement draws tiles. Under the order lock, `settle_order` seeds a cryptographically secure generator from the operating system. It samples each draw independently and uniformly with replacement from the frozen pool. A design has probability 1/N per draw in a pool of N designs. Repeats receive distinct copy IDs. The private order stores one quantity-one `drawn` line for each `instances` entry in the same order. The buyer's receipt shows these lines in `offer.items`. The stored offer's `items` stays empty.

A verified production payment issues new permanently frozen instances in the existing tile inventory. Each has an immutable `shop_bindings` row with order and line ordinal. Draws, receipt, inventory and bindings commit together. A failed transaction leaves no partial delivery. Retries, concurrent webhooks and reconciliation return the committed result without rerolling. Refunds and disputes mark the receipt for review and retain original copies. Non-demo staging sandbox payments issue isolated staging inventory. Explicit demos, older receipt-only sandbox purchases, mock purchases and other test environments cannot create playable inventory.

## Hosted play

Signed game schema 5 accepts up to 27 zero-based starter slot replacements per seat. The server exposes 15 pinned v1 tile designs. Publishing, public listing and new purchases use the same definition check. Each replacement signs its slot, permanent instance ID and design ID. These IDs become public game data. Receipt details and provider identifiers stay private. The server requires an active account key and checks the exact frozen instance, account, paid order, ordinal and design before admitting a seat. Production accepts grants only on `ododo-production-v1` from its live scope. Staging accepts grants only on `ododo-staging-v1` from its sandbox scope. Issued copies cannot be reused within one game. Distinct copies of one design remain subject to the normal draft limits.

Both benches must admit a legal 11-tile selection. The signed seven-tile opening and four-tile extension use the personalized decks. The ledger can replay the game offline from the signed replacements and pinned designs, even after catalog edits or a later dispute. A refund or dispute prevents future admission of the affected copies. Earlier schemas retain their original dealing rules. After the first J7 game, all readers must support projection 7 and bench draft 3, including historical schema 5 games.

## Compatibility and tests

The additive migration is `004_shop.sql`. The new fields use existing JSON columns. Older fixed orders omit `draw_count`, `pool` and `drawn`. Upgrade all order writers before publishing random packs. Once a random pack exists, use a rollback build that preserves these fields through every order and catalog update.

Run the storage suite with `cargo test --locked -p apa-kan-store --all-features --test shop`. Set `ODODO_SHOP_TEST_URL` to a disposable PostgreSQL database with pgvector for the PostgreSQL case. The tests use fixture mappings and make no Stripe requests.
