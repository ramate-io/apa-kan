# Pack and Shop acceptance

Chromium, signed accounts, the built WASM account client and disposable PostgreSQL. These captures use the local payment simulator. All accounts and goods are synthetic. The script replaces only the canvas bootstrap for this test. Run the separate hosted canvas suite to verify gameplay.

The first Checkout stays open across a price change from $2.99 to $4.99. The buyer receives three copies of the original items, including on a second device linked by QR. The second buyer receives the two revised copies after retirement. Anonymous, foreign and stale requests fail. The browser cannot issue inventory through a redirect. The test checks the database after reload and verifies that no demo copies enter the game.

Build the locked server, Admin and web bundle. Install the dependencies in packaging/web/smoke and provide Chromium and a PostgreSQL installation with pgvector. Run from the repository root.

```sh
SMOKE_OUT="$PWD/smoke-out/shop" node packaging/web/smoke/shop.mjs
```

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
