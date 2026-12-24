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
    python3 apa-kan/net/tests/host_browser.py "$out/debug/examples/host_probe" "$out/probe"
"""
import argparse
import json
import pathlib
import secrets
import shutil
import subprocess
import time

from playwright.sync_api import sync_playwright


def play(native, page, base, game, web, draft):
    assert native.stdout.readline().strip() == "created"
    # Start at a real local document so Chromium can classify its address space.
    # Serve only the compiled test module and WASM locally via Playwright.
    for name in ["host_probe.js", "host_probe_bg.wasm"]:
        page.route(base + "/" + name,
                   lambda route, req: route.fulfill(path=web / req.url.split("/")[-1]))
    page.goto(base + "/v1/ledger")
    page.evaluate("""async game => {
        const module = await import('/host_probe.js');
        await module.default();
        window.player = new module.Probe(location.origin, game, 2);
    }""", game)

    def command(line):
        print(line, file=native.stdin, flush=True)
        return json.loads(native.stdout.readline())

    deadline = time.monotonic() + 90
    ready = None
    while time.monotonic() < deadline:
        # Stay subscribed past one old polling period before taking the seat.
        act = ready is not None and time.monotonic() - ready > 1.8
        one = command("play" if act else "tick")
        two = page.evaluate("act => JSON.parse(player.step(performance.now(), act))", act)
        if ready is None:
            if one and two and one["ready"] and two["ready"]:
                assert one["seq"] == two["seq"] == 1
                ready = time.monotonic()
        else:
            for state in [one, two]:
                assert state["ready"] and state["gets"] == 1
            if one["done"] and two["done"]:
                assert one == two and one["seq"] == one["moves"] + (11 if draft else 3)
                assert command("verify") == json.loads(page.evaluate("player.view()"))
                print("NoPeer native/browser", one["moves"], "moves,", one["seq"],
                      "commits, one initial GET each, both match verified replay")
                return
        time.sleep(0.005)
    raise TimeoutError("hosted match failed to finish")


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("native", type=pathlib.Path)
    parser.add_argument("web", type=pathlib.Path)
    parser.add_argument("--port", type=int, default=34165)
    parser.add_argument("--draft", action="store_true", help="sign and replay the full 7 + 4 selection")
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
                play(native, browser.new_page(), base, game, args.web, args.draft)
            finally:
                native.stdin.close()
        browser.close()
