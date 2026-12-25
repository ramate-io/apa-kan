# Rated Head-to-Head

Choose **Online**, pick **5 minutes** or **2 + 1**, then review your saved deck and choose **Find match**. Cancel from the same screen. **Challenge** still creates an untimed private invite. Practice, local hand-off and offline divisions leave the account rating alone.

| Practice opponent | How it plays |
|---|---|
| Squib | Greedy evaluation favors an immediate gain. |
| Captain | Minimax evaluates the opponent’s replies. |
| Waking Rose | Monte Carlo tree search samples different continuations. |

These names also work in links such as `#/h2h?bot=waking-rose`. The portraits are display tiles. No tile changes ownership. Existing engine names still work in links and game logs. The descriptions describe search behavior and imply no measured strength ranking.

## Pairing and clocks

The client posts a signed owned-deck creation offer to `/v1/matchmaking`. The stream ID binds a clock preset, issue time and random nonce. The server authenticates the offer and checks inventory. It prefers the nearest rating for the same time control, breaking ties by wait time. The window starts at 150 Elo either way and expands by 100 every 20 seconds of the longer wait. Accounts have one ticket or active match at a time.

Clients refresh every two seconds. A silent ticket drops out of pairing after 45 seconds. An offer expires after ten minutes. Cancel signs a cancellation for the same stream. If a match has already been reserved, the server returns its ID. The matching request creates the ledger. The waiting account joins with its reserved deck. The normal signed draft and game transactions follow.

Setup expires without a rating change after five minutes of inactivity. The first clock starts when both benches are ready. A server timestamp determines the remaining time. A completed move adds one second in 2 + 1. A win, loss, draw or resignation settles both account ratings with K = 32, including a win on time. The score endpoint reports the signed change in thousandths of an Elo point from seat one's perspective.

## Storage and deployment

Apply migration 006 before serving rated requests. Deploy the API before the web bundle. Use the same ledger, database and synchronized time on all replicas. The database holds a versioned queue and active game clocks. A conditional update serializes reservations across replicas. A 30-second lease lets the next request recover the ledger head after an interrupted write. Final scores, both rating updates and removal from the active pool commit together.

Read `GET /v1/matchmaking/{id}` for the authoritative clock and final result. A timeout can end the match without a new signed move. The signed game stream still replays the last board position. Expiry is evaluated on requests. Each search also checks for an abandoned match, even when neither player returns. If both clients disconnect, rating settlement can wait for another request. The shared snapshot is intended for small launch traffic. Benchmark concurrent queues and partition active state before scaling up.

## Verification

Run `cargo test --locked -p apa-kan-server --lib --test e2e_games` for pairing, signed drafts, invalid transactions, clock increments, late moves and settlement. With a disposable hosted web bundle and matching API, run the Playwright script under `packaging/web/smoke` with `SMOKE_URL` set to the web origin and `SMOKE_ONLY_HOSTED=1 SMOKE_RANKED=1`. This creates two browser accounts.
