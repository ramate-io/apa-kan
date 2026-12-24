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
            check(json.loads(body)["status"] == "ok", "API healthy")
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
with get("https://admin." + domain + "/") as response:
    location = urllib.parse.urlsplit(response.headers.get("location", "")).hostname
    check(response.status in (401, 403) or
          (response.status in (302, 303, 307) and location in ("accounts.google.com", "iap.googleapis.com")),
          "unauthenticated admin request blocked")
for key, digest in release["images"].items():
    service = "ododo-" + key
    info = json.loads(cloud("run", "services", "describe", service, "--region=" + REGION, "--format=json"))
    check(info["spec"]["template"]["spec"]["containers"][0]["image"].endswith("@" + digest),
          service + " digest")
    check(info["status"]["latestCreatedRevisionName"] == info["status"]["latestReadyRevisionName"],
          service + " ready")
    if key == "admin":
        annotations = info["metadata"]["annotations"]
        check(annotations.get("run.googleapis.com/iap-enabled") == "true" and
              annotations.get("run.googleapis.com/default-url-disabled") == "true",
              "Cloud Run IAP enabled and default URL disabled")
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
