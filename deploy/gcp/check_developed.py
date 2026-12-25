"""Read-only preflight with the candidate reader and the current managed ledger."""
import os
from pathlib import Path
import subprocess as sp
import tempfile
import time
import urllib.parse

from database import cloud, connection, env, secret
from rollout import Archive, Run, REPO


def preflight():
    if env not in ("staging", "production"):
        raise SystemExit("Select staging or production")
    run = Run(env)
    current = Archive(env).refresh().current()
    pin = current["admin_account"]
    run.serving("server", current["images"]["server"])
    run.check_access_config(pin)
    operator = run.public_operator()
    binary = REPO / "target/debug/ododo-migrate"
    if not binary.is_file():
        raise SystemExit("Build the candidate migration binary")
    with tempfile.TemporaryDirectory(dir="/tmp") as directory:
        proxy = sp.Popen(["cloud-sql-proxy", "--gcloud-auth", "--quiet", "--unix-socket", directory, connection])
        try:
            socket = Path(directory) / connection
            for _ in range(60):
                if (socket / ".s.PGSQL.5432").exists():
                    break
                if proxy.poll() is not None:
                    raise SystemExit("Proxy unavailable")
                time.sleep(1)
            else:
                raise SystemExit("No database socket")
            password = urllib.parse.urlparse(cloud("secrets", "versions", "access", "1", "--secret=" + secret)).password
            if not password:
                raise SystemExit("Missing application credential")
            database = "postgres://ododo_app:" + urllib.parse.quote(password, safe="") + "@localhost/ododo?host=" + str(socket)
            sp.run([binary, "developed-check", pin, operator], check=True,
                   env={"APAKAN_CHAIN_ID": "ododo-" + env + "-v1", "APA_KAN_DATABASE_URL": database})
        finally:
            proxy.terminate()
            proxy.wait(timeout=15)


if __name__ == "__main__":
    preflight()
