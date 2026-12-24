"""Record one successful staging build or copy exactly its tested digests."""
import json
import os
import re
import subprocess as sp
import sys
from tempfile import TemporaryDirectory
from pathlib import Path

from synth import ROOT, SERVICES, REGION, project_for

env = os.environ["ODODO_ENV"]
project = project_for(env)
staging = project_for("staging")
registry = REGION + "-docker.pkg.dev"


def output(*cmd):
    return sp.check_output(cmd, text=True).strip()


def image(p, service):
    return f"{registry}/{p}/ododo/{service}"


extra = {}
if env == "staging":
    build_id, sha, *selected = sys.argv[1:]
    if not re.fullmatch("[0-9a-f]{40}", sha):
        raise SystemExit("Expected full Git revision")
    build = json.loads(output("gcloud", "builds", "describe", build_id,
                              "--region=" + REGION, "--project=" + staging, "--format=json"))
    if build["status"] != "SUCCESS":
        raise SystemExit("Staging build did not succeed")
    results = {i["name"]: i["digest"] for i in build["results"]["images"]}
    if selected:
        if not set(selected) <= set(SERVICES):
            raise SystemExit("Unknown service")
        old = json.loads((ROOT / "releases/staging.json").read_text())
        images = old["images"]
        if "restart" in old:
            extra["restart"] = old["restart"]
        extra["sources"] = old.get("sources", {k: dict(sha=old["sha"], build=old["build"]) for k in SERVICES})
        for key in selected:
            images[key] = results[image(staging, key) + ":" + sha]
            extra["sources"][key] = dict(sha=sha, build=build_id)
    else:
        images = {k: results[image(staging, k) + ":" + sha] for k in SERVICES}
else:
    source = json.loads((ROOT / "releases/staging.json").read_text())
    images, sha, build_id = source["images"], source["sha"], source["build"]
    if "sources" in source:
        extra["sources"] = source["sources"]
    if sys.argv[1:] != [sha] or not re.fullmatch("[0-9a-f]{40}", sha):
        raise SystemExit("Pass the verified staging SHA explicitly")
    with TemporaryDirectory() as directory:
        os.environ["DOCKER_CONFIG"] = directory
        Path(directory, "config.json").write_text(json.dumps({"credHelpers": {registry: "gcloud"}}))
        for key in SERVICES:
            digest = images[key]
            if not re.fullmatch("sha256:[0-9a-f]{64}", digest):
                raise SystemExit("Invalid digest")
            target = image(project, key) + ":" + sha
            sp.run(["crane", "copy", image(staging, key) + "@" + digest, target], check=True)
            if output("crane", "digest", target) != digest:
                raise SystemExit("Digest mismatch")
admin = output("gcloud", "secrets", "describe", f"ododo-{env}-admin-seed",
               "--project=" + project, "--format=value(annotations.admin_account)")
if not re.fullmatch("[a-f0-9]{64}", admin):
    raise SystemExit("Missing public admin annotation")
release = dict(project=project, environment=env, admin_account=admin, sha=sha, build=build_id, images=images, **extra)
(ROOT / "releases").mkdir(exist_ok=True)
(ROOT / "releases" / (env + ".json")).write_text(json.dumps(release, indent=2) + "\n")
