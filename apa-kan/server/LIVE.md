# Hosted game subscriptions

All writes still use the signed HTTP endpoint. A public spectator or player
opens `GET /v1/games/{id}/live` as a WebSocket. JSON text frames use
[the v1 enums](../tx/src/live.rs). Never send credentials in URLs or record
WebSocket payloads.

1. Send `Subscribe(LedgerHead)` within five seconds. Use the **next ledger
   index** and the complete preceding hash, including setup and lifecycle
   entries. A subscriber can start from a view or the zero genesis cursor.
2. Process each `Commit` in sequence, including those preceding `Ready`.
   The hash, signed body and metadata match the existing `/txs` response.
   Recover on `Resync`, disconnect, gaps or conflicting parents via a fresh
   view or `/txs?from=n`, then reconnect. Backlogs over 48 require HTTP
   recovery. An in-process ring buffers 32 commits. Lagging subscribers
   resync, stalled sends disconnect after five seconds.
3. Send `Ping` at least every 30 seconds. The server replies `Pong` and drops
   sockets without input for over 90 seconds. It checks the durable tip every
   second to catch missed notifications and writes on other instances.
4. Only consenting seats with preview keys send `Direct`. Answer the socket's
   one-time `Challenge` using the existing account challenge format. Check
   the exact chain, stream and key. The five-minute challenge is scoped to
   this socket. No bearer token or admin role is issued. Authority is
   rechecked on signal traffic and every second. Session lifetime is 24 hours.
5. `Paired` assigns a fresh generation to both sockets. Seat 1 offers,
   seat 2 answers. Exchange trickled candidates and end markers under this
   generation. `Restart` assigns a new generation, `Close` opts out.
   Closing the socket also opts out, even before pairing. The latest
   authenticated socket replaces an older one for that seat. `Unpaired`
   means stop direct traffic. Signals are ephemeral, never replayed.
   The inbound limit is 16 KiB per message and 96 frames per second.
   Candidates over 2 KiB and excess signals in the 64-frame queue are dropped.

## Proxy and rollback

Use HTTPS/WSS outside local development. Restrict cross-origin browsers with
`APAKAN_CORS_ORIGINS` (comma-separated exact origins). Without it, the
WebSocket accepts the same HTTPS host or a local HTTP loopback origin.
Native clients can omit Origin. Preserve Host and Origin, disable buffering
and payload logging, and forward the upgrade. Example nginx location inside
a TLS server using an existing `apakan` upstream:

```nginx
location ~ ^/v1/games/[0-9a-z-]+/live$ {
    proxy_pass http://apakan;
    proxy_http_version 1.1;
    proxy_set_header Host $http_host;
    proxy_set_header Upgrade $http_upgrade;
    proxy_set_header Connection "upgrade";
    proxy_buffering off;
    proxy_read_timeout 120s;
}
```

For multiple instances, route WebSockets by game ID for direct negotiation.
Different instances still deliver commits from shared storage but cannot pair
seats with one another. Disable direct mode on either seat to keep WebSocket
push alone. To roll back push as well, reject the upgrade route and leave
HTTP reads and signed writes enabled. Clients can then fall back to polling.
