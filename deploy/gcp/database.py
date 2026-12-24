"""First initialization of an empty Ododo database via Cloud SQL Auth Proxy v2."""
import json
import os
from pathlib import Path
import secrets
import subprocess as sp
import tempfile
import time
import urllib.request

import psycopg
from psycopg import sql
from synth import REGION, project_for

env = os.environ["ODODO_ENV"]
project = project_for(env)
instance = "ododo-pg"
connection = f"{project}:{REGION}:{instance}"
secret = f"ododo-{env}-database-url"
os.environ["CLOUDSDK_CORE_DISABLE_FILE_LOGGING"] = "true"


def cloud(*args, payload=None):
    return sp.check_output(["gcloud", "--no-log-http", "--quiet", "--project=" + project, *args],
                           input=payload).decode().strip()


def initialize():
    names = json.loads(cloud("secrets", "list", "--format=json(name)"))
    if any(item["name"].endswith("/" + secret) for item in names):
        raise SystemExit("Database URL already provisioned. Refusing to rotate credentials.")
    users = json.loads(cloud("sql", "users", "list", "--instance=" + instance, "--format=json(name)"))
    if [u["name"] for u in users] != ["postgres"]:
        raise SystemExit("Expected a new instance with only the default user")
    # Compile before changing the instance. The child receives its URL only in memory.
    sp.run(["cargo", "build", "--locked", "-p", "apa-kan-server", "--bin", "ododo-migrate"], check=True)
    runner = Path(os.environ.get("CARGO_TARGET_DIR", "target")) / "debug/ododo-migrate"
    if not runner.is_file():
        raise SystemExit("Missing local migration runner")
    # The bootstrap password is ephemeral. Never pass a password on the command line.
    admin = secrets.token_hex(32)
    token = cloud("auth", "print-access-token")
    base = f"https://sqladmin.googleapis.com/sql/v1beta4/projects/{project}"
    def request(path, data=None):
        req = urllib.request.Request(base + path, data=data, method="PUT" if data else "GET",
            headers={"Authorization": "Bearer " + token, "Content-Type": "application/json"})
        with urllib.request.urlopen(req, timeout=45) as response:
            return json.load(response)
    op = request(f"/instances/{instance}/users?name=postgres",
                 json.dumps({"name": "postgres", "password": admin}).encode())
    for _ in range(90):
        if op["status"] == "DONE":
            break
        time.sleep(2)
        op = request("/operations/" + op["name"])
    if op["status"] != "DONE" or "error" in op:
        raise SystemExit("Check the SQL user operation in Cloud Console")
    password = secrets.token_hex(32)
    with tempfile.TemporaryDirectory(dir="/tmp") as directory:
        socket = Path(directory) / connection
        proc = sp.Popen(["cloud-sql-proxy", "--unix-socket", directory, connection])
        try:
            for _ in range(90):
                if (socket / ".s.PGSQL.5432").exists():
                    break
                if proc.poll() is not None:
                    raise SystemExit("Proxy stopped")
                time.sleep(1)
            def connect(user, pw):
                return psycopg.connect(host=str(socket), dbname="ododo", user=user,
                                        password=pw, connect_timeout=30)
            with connect("postgres", admin) as db:
                db.execute("CREATE EXTENSION IF NOT EXISTS vector")
                print("vector", db.execute("SELECT extversion FROM pg_extension WHERE extname='vector'").fetchone())
                verifier = db.pgconn.encrypt_password(password.encode(), b"ododo_app", b"scram-sha-256")
                db.execute(sql.SQL("CREATE ROLE ododo_app LOGIN NOSUPERUSER NOCREATEDB NOCREATEROLE PASSWORD {}")
                    .format(sql.Literal(verifier.decode())))
                db.execute("GRANT CONNECT ON DATABASE ododo TO ododo_app")
                db.execute("GRANT USAGE, CREATE ON SCHEMA public TO ododo_app")
                db.execute("GRANT ododo_app TO postgres")
                url = f"postgres://ododo_app:{password}@localhost/ododo?host=/cloudsql/{connection}&sslmode=disable"
                cloud("secrets", "create", secret, "--replication-policy=automatic",
                      "--data-file=-", payload=url.encode())
            local_url = url.replace("/cloudsql/" + connection, str(socket))
            sp.run([runner, "pre"], check=True, env=dict(os.environ, APA_KAN_DATABASE_URL=local_url))
            with connect("ododo_app", password) as db:
                print("Signed in as", db.execute("SELECT current_user").fetchone())
                for table in ["accounts", "ledger_entries"]:
                    print(table, db.execute(sql.SQL("SELECT count(*) FROM {}").format(sql.Identifier(table))).fetchone())
        finally:
            proc.terminate()
            proc.wait(timeout=15)


if __name__ == "__main__":
    initialize()
