"""Run with Python Playwright, Chromium, wasm32 target and matching wasm-bindgen on PATH."""
import math
import os
import shutil
import subprocess
from functools import partial
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from tempfile import TemporaryDirectory
from threading import Thread

from playwright.sync_api import sync_playwright

ROOT = Path(__file__).resolve().parents[2]
TARGET = "wasm32-unknown-unknown"

# One browser clock. Worker time includes postMessage and the polling delay.
RUN = """
async (wrongKey) => {
    const {default: init, Probe} = await import('./sign_probe.js');
    await init();
    const start = performance.now();
    const job = new Probe(window.seq = (window.seq || 0) + 1, wrongKey);
    const prepared = performance.now();
    try {
        job.start();
        const queued = performance.now();
        while (!job.poll()) {
            if (performance.now() - start > 20000) throw Error('probe timeout');
            await new Promise(resolve => setTimeout(resolve, 1));
        }
        const received = performance.now();
        if (!job.verify()) throw Error('wrong body ID or signature');
        return [prepared-start, queued-prepared, received-queued, performance.now()-received];
    } catch (error) {
        if (typeof error !== 'string') throw error;
        return error;
    } finally {
        job.free();
    }
}
"""


def check(browser, url):
    page = browser.new_page()
    page.goto(url)
    # A game link can have a path as well as a hash. Assets still live at root.
    page.evaluate("""() => {
        const base = document.createElement("base");
        base.href = "/";
        document.head.append(base);
        history.replaceState(null, "", "/game/example");
    }""")
    samples = [page.evaluate(RUN, False) for _ in range(21)]
    assert "does not match" in page.evaluate(RUN, True)
    page.close()
    # A missing worker must fail the pending move, never sign in the renderer.
    page = browser.new_page()
    page.route("**/sign-worker.js", lambda route: route.abort())
    page.goto(url)
    assert page.evaluate(RUN, False) == "Move signing failed"
    page.close()
    print("Chromium", browser.version, "dev WASM, ms, cold n=1 and warm n=20 p50/p95/p99")
    for i, name in enumerate(["prepare", "enqueue", "worker to poll", "verify"]):
        warm = sorted(row[i] for row in samples[1:])
        print(name, round(samples[0][i], 2),
              [round(warm[math.ceil(p * len(warm)) - 1], 2) for p in (.5, .95, .99)])


def main():
    os.chdir(ROOT)
    subprocess.run(["cargo", "build", "-p", "apa-kan", "--no-default-features", "--locked",
                    "--bin", "apa-kan-sign", "--example", "sign_probe", "--target", TARGET],
                   check=True)
    target = Path(os.environ.get("CARGO_TARGET_DIR", "target")) / TARGET / "debug"
    with TemporaryDirectory(dir=target) as out, sync_playwright() as playwright:
        for wasm in ["apa-kan-sign.wasm", "examples/sign_probe.wasm"]:
            subprocess.run(["wasm-bindgen", "--target", "web", "--no-typescript",
                            "--out-dir", out, target / wasm], check=True)
        shutil.copy("apa-kan/game/web/sign-worker.js", out)
        Path(out, "index.html").write_text('<link rel="icon" href="data:,">')
        handler = partial(SimpleHTTPRequestHandler, directory=out)
        with ThreadingHTTPServer(("127.0.0.1", 0), handler) as server:
            Thread(target=server.serve_forever, daemon=True).start()
            browser = playwright.chromium.launch(executable_path=shutil.which("chromium"))
            try:
                check(browser, f"http://127.0.0.1:{server.server_port}")
            finally:
                browser.close()
                server.shutdown()


if __name__ == "__main__":
    main()
