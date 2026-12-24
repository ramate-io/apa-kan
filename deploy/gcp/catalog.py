"""Seed missing admin thumbnails from the release before opening traffic."""
from pathlib import Path
import subprocess as sp
import tempfile
import time
import tomllib
from urllib.parse import urlparse

import psycopg

from database import cloud, connection, secret

assets = Path("apa-kan/game/assets")
rows = []
for item in tomllib.loads((assets / "characters/manifest.toml").read_text())["characters"]:
    if "path" not in item:
        continue
    path = (assets / item["path"]).resolve()
    if not path.is_relative_to(assets.resolve()) or path.suffix != ".png":
        raise SystemExit("Unexpected asset path")
    data = path.read_bytes()
    if not data.startswith(b"\x89PNG\r\n\x1a\n"):
        raise SystemExit("Unexpected asset type")
    rows.append((item["id"], item["display_name"], data))

with tempfile.TemporaryDirectory(dir="/tmp") as directory:
    proc = sp.Popen(["cloud-sql-proxy", "--unix-socket", directory, connection])
    try:
        socket = Path(directory) / connection
        for _ in range(60):
            if (socket / ".s.PGSQL.5432").exists():
                break
            if proc.poll() is not None:
                raise SystemExit("Proxy stopped")
            time.sleep(1)
        password = urlparse(cloud("secrets", "versions", "access", "1", "--secret=" + secret)).password
        with psycopg.connect(host=str(socket), dbname="ododo", user="ododo_app",
                             password=password, connect_timeout=30) as db:
            with db.cursor() as cursor:
                cursor.executemany("""
                  INSERT INTO character_catalog (character_id,display_name,image_png,created_at_unix)
                  VALUES (%s,%s,%s,EXTRACT(EPOCH FROM NOW())::bigint)
                  ON CONFLICT (character_id) DO UPDATE SET image_png=excluded.image_png
                  WHERE character_catalog.image_png IS NULL""", rows)
                print("New thumbnails", cursor.rowcount)
            count, = db.execute("SELECT count(*) FROM character_catalog WHERE image_png IS NOT NULL AND character_id=ANY(%s)",
                                ([r[0] for r in rows],)).fetchone()
            if count != len(rows):
                raise SystemExit("Incomplete admin previews")
            print("Verified", count, "previews")
    finally:
        proc.terminate()
        proc.wait(timeout=15)
