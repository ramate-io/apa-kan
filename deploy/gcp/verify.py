"""Public HTTPS, Cloud Run and persistent hosted game checks. Do not log cookies."""
import json
import os
from pathlib import Path
import socket
import subprocess
import sys
import urllib.error
import urllib.parse
import urllib.request

from synth import project_for, REGION, ROOT

env = os.environ["ODODO_ENV"]
project = project_for(env)
if "ODODO_MANIFEST" in os.environ:
    release = json.loads(Path(os.environ["ODODO_MANIFEST"]).read_text())
elif env in ("staging", "production"):
    from rollout import Archive
    release = Archive(env).refresh().current()
else:
    release = json.loads((ROOT / "releases" / (env + ".json")).read_text())
domain = "ododo.org" if env == "production" else env + ".ododo.org"
game = "https://" + domain
api = "https://api." + domain


class NoRedirect(urllib.request.HTTPRedirectHandler):
    def redirect_request(self, *args):
        return None


def get(url, headers=None):
    try:
        return urllib.request.build_opener(NoRedirect).open(
            urllib.request.Request(url, headers=headers or {}), timeout=60)
    except urllib.error.HTTPError as exc:
        return exc


def cloud(*args):
    return subprocess.check_output(["gcloud", *args, "--project=" + project], text=True).strip()


def check(condition, message):
    if not condition:
        raise SystemExit("Failed: " + message)
    print("OK", message)


ip = cloud("compute", "addresses", "describe", "ododo-https", "--global", "--format=value(address)")
for host in [domain, "api." + domain, "admin." + domain]:
    check(socket.gethostbyname(host) == ip, host + " DNS " + ip)
for url in (game, game + "/health", api + "/health"):
    with get(url) as response:
        body = response.read()
        check(response.status == 200, url)
        if url == game:
            check(api.encode() in body and b"<title>Ododo</title>" in body, "runtime game configuration")
        if url == api + "/health":
            health = json.loads(body)
            check(health["status"] == "ok", "API healthy")
            if "compatibility" in release:
                check(health.get("compatibility") == release["compatibility"], "API compatibility")
if release.get("compatibility", {}).get("ranked") == 1:
    # Exercise snapshot and result storage without joining the public queue.
    with get(api + "/v1/matchmaking/rank-v1-5-0-000000000000000000000000") as response:
        check(response.status == 404, "ranked score lookup for an absent game")
if release.get("compatibility", {}).get("projection", 0) >= 4:
    from payments import ENROLLMENT
    with get(api + "/v1/shop/offers") as response:
        catalog = json.load(response)
        expected = "live" if env == "production" else "sandbox"
        if env in ENROLLMENT:
            check(catalog["environment"] == env and catalog["mode"] == expected, "Stripe environment and mode")
            check(catalog["enabled"] == ENROLLMENT[env][3], "purchase switch")
        else:
            check(not catalog["enabled"] and not catalog["offers"], "payments disabled pending enrollment")
        for offer in catalog["offers"]:
            check(env != "production" or not offer["demo"], "demo isolation")
            if release["compatibility"].get("random_packs") == 1:
                pool = offer["pool"]
                check(not offer["items"] and 1 <= offer["draw_count"] <= 27
                      and len(pool) == len({line["grant"]["core_tile_id"] for line in pool}) == 15
                      and all(line["quantity"] == 1 for line in pool),
                      "random pack draw count and eligible designs")
            else:
                check(offer["items"], "disclosed catalog")
    for path in ("/v1/shop/orders", "/v1/admin/packs"):
        with get(api + path) as response:
            check(response.status in (401, 403), "private " + path)
    try:
        urllib.request.urlopen(urllib.request.Request(api + "/v1/payments/stripe/webhook", data=b"{}"), timeout=15)
    except urllib.error.HTTPError as exc:
        check(exc.code in ((400,) if env in ENROLLMENT else (503,)), "unsigned webhook rejected")
    else:
        raise SystemExit("Unsigned webhook accepted")
with get(game + "/apa-kan_bg.wasm", {"Accept-Encoding": "gzip"}) as response:
    check(response.status == 200 and response.headers.get("Content-Encoding") == "gzip"
          and response.read(2) == b"\x1f\x8b", "compressed WASM")
for origin in (game, "https://example.invalid"):
    with get(api + "/v1/ledger", {"Origin": origin}) as response:
        check(response.headers.get("access-control-allow-origin") == (game if origin == game else None),
              "CORS " + origin)
        ledger = json.load(response)
        check(ledger["backend"] == "postgres" and ledger["chain"] == f"ododo-{env}-v1",
              "Postgres ledger and chain")
def check_panel(iap):
    panel = "https://admin." + domain
    with get(panel + "/") as response:
        if iap:
            # First deploy the new image behind the existing policy. A separate
            # stack apply checks its live digest before retiring that policy.
            check(os.environ.get("ODODO_SIGNER_ONLY") != "1", "IAP removal pending")
            check(response.status in (401, 403) or
                  urllib.parse.urlsplit(response.headers.get("location", "")).hostname in
                  ("accounts.google.com", "iap.googleapis.com"), "prior login gate")
            return
        body = response.read()
        check(release.get("browser_signer") == 1 and response.status == 200 and
              b'id="admin-login"' in body and b'name="seed_hex"' not in body and
              "no-store" in response.headers.get("cache-control", ""), "browser signer login")
    for path in ("characters", "tiles", "pass", "packs", "access"):
        with get(panel + "/" + path) as response:
            check(response.status == 303 and response.headers.get("location") == "/",
                  "panel session required for " + path)
    with get(panel + "/assets/bindings_bg.wasm") as response:
        check(response.status == 200 and response.read(4) == b"\x00asm", "signer available")


for key, digest in release["images"].items():
    service = "ododo-" + key
    info = json.loads(cloud("run", "services", "describe", service, "--region=" + REGION, "--format=json"))
    active = [t["revisionName"] for t in info["status"]["traffic"] if t.get("percent") == 100]
    check(len(active) == 1, service + " serving one revision")
    revision = json.loads(cloud("run", "revisions", "describe", active[0], "--region=" + REGION, "--format=json"))
    check(revision["spec"]["containers"][0]["image"].endswith("@" + digest), service + " serving digest")
    check(any(c["type"] == "Ready" and c["status"] == "True" for c in revision["status"]["conditions"]),
          service + " ready")
    if key == "admin":
        annotations = info["metadata"]["annotations"]
        check_panel(annotations.get("run.googleapis.com/iap-enabled") == "true")
        check(annotations.get("run.googleapis.com/default-url-disabled") == "true",
              "Cloud Run default URL disabled")
        check(annotations.get("run.googleapis.com/ingress") == "internal-and-cloud-load-balancing",
              "admin ingress limited to internal and load balancer")
        number = info["metadata"]["namespace"]
        direct = f"https://{service}-{number}.{REGION}.run.app/"
        with get(direct) as response:
            check(response.status in (403, 404), "direct admin URL blocked")
if len(sys.argv) == 2:
    saved = json.loads(Path(sys.argv[1]).read_text())
    with get(api + "/v1/games/" + urllib.parse.quote(saved["gameId"], safe="")) as response:
        game_view = json.load(response)
        check(game_view["ledger"] == saved["ledger"] and all(game_view["seats"]),
              "hosted game and ledger head persisted across revision")
