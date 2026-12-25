# Pack and Shop acceptance

## Random packs

The browser rehearsal uses Chromium, signed accounts, the built WASM account client, disposable PostgreSQL and a loopback payment simulator. All accounts and goods are synthetic. The script skips the canvas bootstrap. Run the hosted canvas suite separately to verify gameplay.

The admin publishes three draws for $2.99, then changes the offer to two draws for $4.99. Before Checkout, a buyer sees all 15 possible designs. Each has a 1 in 15 chance on every independent draw. Designs can repeat within a pack and no design is guaranteed. Tiles stay bound to the buying account and have no trading or cash value.

The script checks the purchased draw count and immutable pool against PostgreSQL, then compares the ordered results and copy IDs with the receipt after reload and on a second device linked by QR. The first open payment retains its original terms through repricing. The second retains its terms after retirement. The script also checks cancellation, failed payment, expiration, stale offers, anonymous and foreign receipt access, and demo inventory isolation.

A separate browser-only fixture substitutes two private order responses. It checks that a fixed receipt still shows its original quantities and that two copies of one random design can occupy different slots in the WASM deck editor. It restores the starter deck afterward. The fixture never submits a game or creates inventory.

Build the locked server, Admin and web bundle. Install the dependencies in packaging/web/smoke and provide Chromium and a PostgreSQL installation with pgvector. Run from the repository root.

```sh
SMOKE_OUT="$PWD/smoke-out/shop" node packaging/web/smoke/shop.mjs
```

## Random pack captures

These captures show the disposable browser rehearsal. The results are examples. Each new purchase draws independently.

| Screen | Desktop | Phone | Narrow |
|---|---|---|---|
| Editor | [1280px](editor-1280.png) | [390px](editor-390.png) | [320px](editor-320.png) |
| Review | [1280px](review-1280.png) | [390px](review-390.png) | [320px](review-320.png) |
| Offers | [1280px](offers-1280.png) | [390px](offers-390.png) | [320px](offers-320.png) |
| Buyer review | [1280px](buyer-review-1280.png) | [390px](buyer-review-390.png) | [320px](buyer-review-320.png) |
| Reprice | [1280px](reprice-1280.png) | [390px](reprice-390.png) | [320px](reprice-320.png) |
| Stale | [1280px](stale-1280.png) | [390px](stale-390.png) | [320px](stale-320.png) |
| Receipt | [1280px](receipt-1280.png) | [390px](receipt-390.png) | [320px](receipt-320.png) |
| Owned | [1280px](owned-1280.png) | [390px](owned-390.png) | [320px](owned-320.png) |
| Linked tiles | [1280px](linked-tiles-1280.png) | [390px](linked-tiles-390.png) | [320px](linked-tiles-320.png) |
| Cancelled | [1280px](cancelled-1280.png) | [390px](cancelled-390.png) | [320px](cancelled-320.png) |
| Failed | [1280px](failed-1280.png) | [390px](failed-390.png) | [320px](failed-320.png) |
| Expired | [1280px](expired-1280.png) | [390px](expired-390.png) | [320px](expired-320.png) |
