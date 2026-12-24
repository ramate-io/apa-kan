# Optional direct previews

Both players must agree to disclose network candidates, which can reveal public
and local addresses to each other. Use server-only play for privacy. Creating a
`WebRtcPeer` does no network work. Start it only after the authenticated host
pairs both seats, using its fresh generation. Seat 1 creates the offer. Both
seats negotiate SCTP stream 0 with ordering disabled and zero retransmissions.
The DataChannel accepts only opaque preview packets up to 128 bytes. A full
queue or congested channel can drop a preview. Signed HTTP submissions and host
events remain independent of the direct path.

The browser uses RTCPeerConnection and native clients use webrtc-rs. Both
implementations handle ICE checks and maintenance. On failure, request a new
pairing through the host. Replacing a path drops its queues and detaches old
callbacks. Keep the game's encryption state and counters across path changes.

## Self-hosted STUN

LAN tests need no STUN server. For NAT traversal, point a DNS A record such as
`stun.example.org` at the host's public address. Publish AAAA only if reachable.
Allow inbound UDP 3478 and replies, bypass the HTTP proxy, and rate limit public
traffic. Run an established service such as coturn in STUN-only mode as an
unprivileged user with a dedicated configuration file.

```ini
# stun.conf
stun-only
listening-port=3478
no-tcp
no-tls
no-dtls
no-cli
```

```sh
turnserver -c ./stun.conf
```

Pass `Some("stun:stun.example.org:3478".into())` to `WebRtcPeer::new`.
Set `APAKAN_STUN_URL=stun:stun.example.org:3478` at runtime on desktop or at build time on WASM and mobile.
Only `stun:` URLs are accepted. No relay or third-party service is required.
Verify from a NATed client on a different network. In Chromium, open
`chrome://webrtc-internals` locally before starting a consenting match and
look for a local ICE candidate of type `srflx`. Check the selected candidate
pair separately. A reflexive address alone does not prove connectivity.
Do not export diagnostics containing candidates, descriptions or credentials.
Blocked UDP and some NAT pairs require server-only play.

## Connectivity probes

The ignored test uses two native endpoints and then forces a new generation.
The Python probe drives the same Rust adapter compiled for native and WASM,
in both offer directions and between two isolated Chromium contexts. It passes
signaling in memory, sends synthetic 128-byte packets in both directions and
reports elapsed time on a single monotonic clock, including harness overhead.
With `--idle 60`, the second sample measures packet exchange after one minute
of inactivity. These isolate ICE and DataChannel behavior. They do not test
host authorization, encryption or rendering.

Run from the workspace root with the locked wasm-bindgen CLI, the
`wasm32-unknown-unknown` target, Chromium and Python Playwright installed.

```sh
cargo test -p apa-kan-net --features webrtc --test peer -- --ignored --nocapture
cargo build -p apa-kan-net --features webrtc --example peer_probe
cargo build -p apa-kan-net --features webrtc --example peer_probe --target wasm32-unknown-unknown
out=${CARGO_TARGET_DIR:-target}
wasm-bindgen --target web --out-dir "$out/probe" "$out/wasm32-unknown-unknown/debug/examples/peer_probe.wasm"
python3 apa-kan/net/tests/peer_browser.py "$out/debug/examples/peer_probe" "$out/probe" --idle 60
```

### Observations on Linux x86-64

The adapter build at `0ed519d` used Rust 1.95 with the dev profile and concurrent
builds on a shared four-core quota. In eight runs of the ignored test, each
using a new process on the same machine with no STUN, the first tiny synthetic
packet reached both native endpoints in the following times. Percentiles use
nearest ranks. The re-pair starts after replacing the old generation, excluding
failure detection and host signaling.

| Stage | Success | p50 ms | p95 ms | p99 ms |
|---|---:|---:|---:|---:|
| First negotiation | 8/8 | 279.8 | 1182.4 | 1182.4 |
| Fresh generation | 8/8 | 1095.5 | 1221.7 | 1221.7 |

Running the Python probe with `--native-only --idle 60` took 213.1 ms for
initial bidirectional 128-byte delivery and 11.7 ms for a second exchange
after the idle minute. This single sample includes subprocess overhead.
Managed Chromium 156.0.8078.79 disabled non-proxied UDP. It exchanged offers
and answers but produced zero candidates, so neither mixed order nor the
browser pair connected. Rerun on an environment allowing WebRTC UDP.
External NAT traversal, public STUN and physical handoffs remain unverified.
