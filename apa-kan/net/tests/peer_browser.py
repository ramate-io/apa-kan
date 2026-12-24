"""Use real WebRTC on the local machine. See PEER.md for build steps."""
import argparse
import contextlib
import json
import pathlib
import shutil
import subprocess
import time

from playwright.sync_api import sync_playwright


@contextlib.contextmanager
def endpoint(browser, kind, args):
    if kind == "native":
        with subprocess.Popen([args.native], stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                              text=True) as peer:
            def step(command):
                print(json.dumps(command), file=peer.stdin, flush=True)
                return json.loads(peer.stdout.readline())
            try:
                yield step
            finally:
                peer.stdin.close()
        return
    page = browser.new_page()
    try:
        # No live web service. Serve only these two build products in memory.
        page.route("**/*", lambda route: route.abort())
        page.route("http://localhost/", lambda route: route.fulfill(content_type="text/html", body="<html></html>"))
        for name in ["peer_probe.js", "peer_probe_bg.wasm"]:
            page.route("http://localhost/" + name,
                       lambda route, name=name: route.fulfill(path=args.web / name))
        page.goto("http://localhost/")
        page.evaluate("""async () => {
            const module = await import('/peer_probe.js');
            await module.default();
            window.step = command => JSON.parse(module.step(JSON.stringify(command)));
        }""")
        yield lambda command: page.evaluate("command => window.step(command)", command)
    finally:
        page.close()


def pair(players, idle):
    clock = time.perf_counter
    start = clock()
    commands = [[{"Connect": 1}], [{"Connect": 2}]]
    connected = [False, False]
    received = [False, False]
    sent = False
    samples = []
    deadline = start + 20
    while clock() < deadline:
        for i, step in enumerate(players):
            for event in step(commands[i].pop(0) if commands[i] else "Poll"):
                if event == "open":
                    connected[i] = True
                elif event == "failed":
                    raise RuntimeError("peer failed")
                elif "packet" in event:
                    assert event["packet"] == [2 - i + len(samples)] * 128
                    received[i] = True
                else:
                    commands[1 - i].append({"Signal": event["signal"]})
        if all(connected) and not sent:
            for index, queue in enumerate(commands):
                queue.append({"Send": index + 1 + len(samples)})
            sent = True
        if all(received):
            samples.append(round((clock() - start) * 1000, 1))
            if not idle or len(samples) == 2:
                return samples
            time.sleep(idle)
            start = clock()
            deadline = start + 5
            sent = False
            received = [False, False]
        time.sleep(0.001)
    raise TimeoutError(f"open={connected} received={received}")


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("native", type=pathlib.Path)
    parser.add_argument("web", type=pathlib.Path)
    parser.add_argument("--idle", type=int, default=0)
    parser.add_argument("--repeat", type=int, default=1)
    args = parser.parse_args()
    with sync_playwright() as driver:
        browser = driver.chromium.launch(executable_path=shutil.which("chromium"))
        print("Chromium", browser.version, flush=True)
        for _ in range(args.repeat):
            for a, b in [("native", "browser"), ("browser", "native"), ("browser", "browser")]:
                with endpoint(browser, a, args) as one, endpoint(browser, b, args) as two:
                    elapsed = pair([one, two], args.idle)
                    print(a, b, "bidirectional delivery ms", elapsed, flush=True)
        browser.close()
