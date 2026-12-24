# Developed C · release verification

These are Chromium screenshots of the Bevy WebGL2 client at 1280 × 800 and 390 × 844 CSS pixels. Playwright clicked the rendered controls. No positions were injected. The two seats used human controls with automated input. This run measures correctness and layout. It supplies no human preference data.

| State | Desktop | Phone |
| --- | --- | --- |
| Six illustrated families and home exclusions | [Guide](guide-desktop.png) | [Guide](guide-phone.png) |
| P2 extension after the secret seven | [Cost and ring limits](draft-desktop.png) | [Cost and ring limits](draft-phone.png) |
| After action 16 | [Play](play-desktop.png) | [Play](play-phone.png) |
| P2 Crown awaiting P1's reply | [Hold](hold-desktop.png) | [Hold](hold-phone.png) |
| P2 wins after the reply | [Result](result-desktop.png) | [Result](result-phone.png) |

The [shared route](../../packaging/web/smoke/crown.json) starts with seed 1. Both seats take the most expensive available legal pick, breaking ties by pool order. On action 22 P2 moves from 8 to 12, completing a Crown on 10, 12, 13 and 15. P1 adds at 19. All four original sites survive action 23. The [native click test](../../apa-kan/game/src/ui/smoke.rs) exercises the same route. The signed Fan fixture tests both a successful defense and a surviving Hold after preview rollback, reconnect and replay.

The cost meter counts emblem adjustments separately from physical rings. The signed boundary fixture admits 18 rings at cost 17 with a Rosette and rejects 17 rings at cost 18 with a Blocker. It verifies the ledger stays unchanged on rejection.

## Reproduce

Use the pinned Rust toolchain and a fresh output directory. The browser driver also covers a bot opponent, inspection, Grove and hosted play. It needs Node, Python and a working Chromium installation or Playwright’s Chromium download.

```sh
cargo test --locked -p apa-kan --lib native_hot_seat_uses_the_browser_crown_route
cargo test --locked -p apa-kan-net exact_hold_survives_or_breaks_after_preview_rollback_and_reconnect
cargo test --locked -p apa-kan-server signed_extensions_enforce_emblem_costs_and_reject_a_suicidal_add
packaging/scripts/build-web.sh
SMOKE_HOLD=1 cargo run --release --locked -p apa-kan-smoke -- --hosted --out "$(mktemp -d)"
```

For independent replay across browser and native seats, follow the [mixed-client instructions](../../apa-kan/net/tests/host_browser.py) against a disposable [local host](../../apa-kan/net/README.md). Run once with `--draft --reconnect` and once with `--reconnect`. Each run starts a new signed game, so match lengths can vary. Compare full projections at every ledger head, including ordered moves, legal actions, canonical nodes, pending masks and result. Reload the browser after four actions. Verify the signed log on reconnect, at pending Holds and at the end.

Read the [compatibility notes](../../apa-kan/net/README.md#deployment-and-rollback) before rolling out. The immutable [earlier experiments](https://github.com/ramate-io/apa-kan/blob/7073baff52caf0a7ee0eca7d278d4cf672fddba9/apa-kan/game/benchmark_results/pattern_sprint/RESULTS.md) used different rules.
