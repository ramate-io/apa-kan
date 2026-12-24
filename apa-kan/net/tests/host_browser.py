"""Run a complete browser/native NoPeer game against a local apa-kan-server.

Use Python Playwright, Chromium and the locked wasm-bindgen CLI. In one terminal
start a disposable local server with the default chain and no production keys.

    PORT=34165 APAKAN_LEDGER_URL=memory cargo run -p apa-kan-server

In another terminal, from the workspace root, build both variants of the same
headless client. Only the polling cadence is driven by this script. Each side
owns its own account key, game session, HTTP client and WebSocket.

    cargo build -p apa-kan-net --features host,webrtc --example host_probe
    cargo build -p apa-kan-net --features host,webrtc --example host_probe --target wasm32-unknown-unknown
    out=${CARGO_TARGET_DIR:-target}
    wasm-bindgen --target web --out-dir "$out/probe" "$out/wasm32-unknown-unknown/debug/examples/host_probe.wasm"
    python3 apa-kan/net/tests/host_browser.py "$out/debug/examples/host_probe" "$out/probe" --draft --reconnect
"""
import argparse
import json
import pathlib
import secrets
import shutil
import subprocess
import time

from playwright.sync_api import sync_playwright


def play(native, page, base, game, web, draft, reconnect):
    assert native.stdout.readline().strip() == "created"
    # Start at a real local document so Chromium can classify its address space.
    # Serve only the compiled test module and WASM locally via Playwright.
    for name in ["host_probe.js", "host_probe_bg.wasm"]:
        page.route(base + "/" + name,
                   lambda route, req: route.fulfill(path=web / req.url.split("/")[-1]))

    def attach():
        page.goto(base + "/v1/ledger")
        page.evaluate("""async game => {
            const module = await import('/host_probe.js');
            await module.default();
            window.player = new module.Probe(location.origin, game, 2);
        }""", game)

    attach()

    def command(line):
        print(line, file=native.stdin, flush=True)
        return json.loads(native.stdout.readline())

    deadline = time.monotonic() + 180
    ready = None
    played = 0
    reloaded = False
    holds = 0
    while time.monotonic() < deadline:
        time.sleep(0.005)
        one = command("tick")
        two = page.evaluate("JSON.parse(player.step(performance.now(), false))")
        if not (one and two and one["ready"] and two["ready"]):
            continue
        if ready is None:
            assert one["seq"] == two["seq"] == 1
            ready = time.monotonic()
        # Stay subscribed past one old polling period before taking the seat.
        if time.monotonic() - ready <= 1.8 or one["seq"] != two["seq"]:
            continue
        assert one == two and one["gets"] == 1
        seq = one["seq"]
        if seq == played:
            continue
        assert seq == played + 1
        # Transfer JSON as text. Parsing seeds as JS numbers loses u64 bits.
        view = json.loads(page.evaluate("player.view()"))
        assert view["v"] == 3 and view == command("view")
        if reconnect and not reloaded and one["moves"] == 4:
            attach()  # New tab document, fresh client, same signing identity.
            reloaded = True
            continue
        position = view["game"]
        hold = position and position.get("hold")
        if hold or (reloaded and one["moves"] == 4):
            assert view == command("audit")
            print("Verified replay at", seq, "hold", hold, flush=True)
            holds += int(bool(hold))
        if one["done"]:
            assert not reconnect or reloaded
            assert seq == one["moves"] + (11 if draft else 3)
            assert command("verify") == view
            print("NoPeer native/browser", one["moves"], "moves,", seq, "commits,",
                  holds, "Holds, reconnected", reloaded, "result", view["result"],
                  "all views matched, signed replay verified")
            return
        # Submit one action per head so no position can escape comparison.
        if position:
            actor = position["to_move"]
        elif seq < 3:
            actor = 3 - seq
        else:
            actor = 1 + (seq - 3) % 2
        if actor == 1:
            command("play")
        else:
            page.evaluate("player.step(performance.now(), true)")
        played = seq
    raise TimeoutError("hosted match failed to finish")


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("native", type=pathlib.Path)
    parser.add_argument("web", type=pathlib.Path)
    parser.add_argument("--port", type=int, default=34165)
    parser.add_argument("--draft", action="store_true", help="sign and replay the full 7 + 4 selection")
    parser.add_argument("--reconnect", action="store_true", help="reload the browser after four moves")
    args = parser.parse_args()
    base = f"http://127.0.0.1:{args.port}"
    game = secrets.token_hex(12)
    with sync_playwright() as driver:
        browser = driver.chromium.launch(executable_path=shutil.which("chromium"))
        print("Chromium", browser.version, flush=True)
        command = [args.native, base, game] + (["--draft"] if args.draft else [])
        with subprocess.Popen(command, stdin=subprocess.PIPE,
                              stdout=subprocess.PIPE, text=True) as native:
            try:
                play(native, browser.new_page(), base, game, args.web, args.draft, args.reconnect)
            finally:
                native.stdin.close()
        browser.close()
