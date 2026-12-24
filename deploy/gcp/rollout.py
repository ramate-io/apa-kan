"""Release application code only. Cloud resources are owned by deploy.py."""
import copy
import json
import os
from pathlib import Path
import re
import subprocess as sp
import sys
import tempfile
import time

from synth import ROOT, REGION, SERVICES, project_for

REPO = ROOT.parent.parent
REGISTRY = REGION + "-docker.pkg.dev"
COMPAT = json.loads((ROOT / "compatibility.json").read_text())
LEGACY = dict(api=1, transaction="apa-kan/tx/v1", rules=1, projection=1, epoch=0)
ORDER = ("server", "admin", "web")


def require(ok, message):
    if not ok:
        raise ValueError(message)


def command(*args, **kw):
    return sp.check_output(args, text=True, **kw).strip()


def image(env, key, digest):
    require(re.fullmatch(r"sha256:[0-9a-f]{64}", digest), "Invalid digest")
    return f"{REGISTRY}/{project_for(env)}/ododo/{key}@{digest}"


def checked(manifest, env):
    require(manifest["project"] == project_for(env) and manifest["environment"] == env, "Wrong environment")
    require(set(manifest["images"]) == set(SERVICES), "Incomplete release")
    for key, digest in manifest["images"].items():
        image(env, key, digest)
    require(re.fullmatch("[0-9a-f]{40}", manifest["sha"]), "Invalid revision")
    return manifest


def select(current, source, selection, floor):
    env = current["environment"]
    checked(current, env)
    checked(source, source["environment"])
    require(selection in (*SERVICES, "all"), "Invalid selection")
    keys = ORDER if selection == "all" else (selection,)
    old = current.get("compatibility", LEGACY)
    new = source.get("compatibility", LEGACY)
    # Once the server accepts signed manual bench events, older readers cannot
    # replay all existing games. Keep a draft-aware server even on rollback.
    if "server" in keys:
        require(new.get("bench_draft", 0) >= old.get("bench_draft", 0),
                "Server cannot read the active bench format")
    elif "web" in keys:
        require(new.get("bench_draft", 0) <= old.get("bench_draft", 0),
                "Upgrade the server before enabling manual benches")
    require(new["epoch"] >= floor, "Cannot roll back across a contract migration")
    for key in ("transaction", "rules", "api"):
        require(old[key] == new[key], f"Explicit {key} transition required")
    result = copy.deepcopy(current)
    result["sources"] = {}
    for key in SERVICES:
        item = source if key in keys else current
        result["images"][key] = item["images"][key]
        result["sources"][key] = item.get("sources", {}).get(key, dict(sha=item["sha"], build=item["build"]))
    if "server" in keys:
        result.pop("compatibility", None)
        if "compatibility" in source:
            result["compatibility"] = new
    result.update(sha=source["sha"], build=source["build"])
    return result, keys


class Archive:
    def __init__(self, env):
        self.env = env
        self.prefix = "gs://" + project_for(env) + "-releases/"
        self.names = set()

    def refresh(self):
        listing = command("gcloud", "storage", "ls", self.prefix + "**")
        self.names = {v.removeprefix(self.prefix) for v in listing.splitlines() if v.startswith(self.prefix)}
        return self

    def get(self, key):
        require(key in self.names, "Missing release record " + key)
        return checked(json.loads(command("gcloud", "storage", "cat", self.prefix + key)), self.env)

    def create(self, key, data):
        command("gcloud", "storage", "cp", "--if-generation-match=0", "-", self.prefix + key,
                input=json.dumps(data, sort_keys=True))
        self.names.add(key)

    def current(self):
        return self.get(max(k for k in self.names if re.fullmatch(r"history/[0-9]+-[0-9]+\.json", k)))

    def floor(self):
        return max([0] + [int(k.split("/")[1]) for k in self.names if k.startswith("floor/")])

    def record(self, data):
        attempt = int(os.environ.get("GITHUB_RUN_ATTEMPT", "1"))
        key = f"history/{time.time_ns():020d}-{attempt}.json"
        print("Release record", key, flush=True)
        self.create(key, data)


def build(archive, sha):
    require(re.fullmatch("[0-9a-f]{40}", sha), "Expected full build SHA")
    project = project_for("staging")
    key = f"builds/{sha}.json"
    if key in archive.names:
        previous = archive.get(key)
        require(previous["sha"] == sha, "Wrong cached build")
        return previous
    require(command("git", "rev-parse", "HEAD") == sha, "New build must match checkout")
    flags = ["--region=" + REGION, "--project=" + project]
    build_id = command("gcloud", "builds", "submit", ".", *flags, "--async", "--format=value(id)",
        "--service-account=projects/" + project + "/serviceAccounts/ododo-builder@" + project + ".iam.gserviceaccount.com",
        "--gcs-source-staging-dir=gs://" + project + "-sources/upload",
        "--config=deploy/cloudbuild.yaml", f"--substitutions=_REGION={REGION},_TAG={sha}", cwd=REPO)
    print("Cloud Build", build_id, flush=True)
    while True:
        info = json.loads(command("gcloud", "builds", "describe", build_id, *flags, "--format=json"))
        if info["status"] not in ("QUEUED", "WORKING", "PENDING"):
            break
        time.sleep(15)
    require(info["status"] == "SUCCESS", "Cloud Build failed")
    outputs = {i["name"]: i["digest"] for i in info["results"]["images"]}
    images = {k: outputs[f"{REGISTRY}/{project}/ododo/{k}:{sha}"] for k in SERVICES}
    data = checked(dict(environment="staging", project=project, images=images, sha=sha, build=build_id,
                        compatibility=COMPAT), "staging")
    archive.create(key, data)
    return data


def copy_images(source, keys):
    with tempfile.TemporaryDirectory() as directory:
        Path(directory, "config.json").write_text(json.dumps({"credHelpers": {REGISTRY: "gcloud"}}))
        env = dict(os.environ, DOCKER_CONFIG=directory)
        for key in keys:
            digest = source["images"][key]
            target = image("production", key, digest).split("@")[0] + ":" + source["sha"]
            sp.run(["crane", "copy", image("staging", key, digest), target], env=env, check=True)
            require(command("crane", "digest", target, env=env) == digest, "Registry digest changed")


class Run:
    def __init__(self, env):
        self.env = env

    def cloud(self, *args):
        return command("gcloud", "run", *args, "--project=" + project_for(self.env),
                       "--region=" + REGION, "--quiet")

    def service(self, key):
        return json.loads(self.cloud("services", "describe", "ododo-" + key, "--format=json"))["status"]

    def serving(self, key, digest):
        active = [t["revisionName"] for t in self.service(key)["traffic"] if t.get("percent") == 100]
        require(len(active) == 1, "Unexpected traffic split")
        revision = json.loads(self.cloud("revisions", "describe", active[0], "--format=json"))
        require(revision["spec"]["containers"][0]["image"] == image(self.env, key, digest),
                "Live revision differs from release history")
        return active[0]

    def prepare(self, key, digest):
        # Untagged 0% revisions can be retired without ever starting. A tag
        # activates the startup probe while the disabled public URL stays disabled.
        self.cloud("services", "update", "ododo-" + key, "--image=" + image(self.env, key, digest),
                   "--no-traffic", "--tag=ododo-candidate")
        status = self.service(key)
        candidate = status["latestCreatedRevisionName"]
        require(any(t.get("tag") == "ododo-candidate" and t.get("revisionName") == candidate
                    and not t.get("percent") for t in status["traffic"]), "Missing zero-traffic candidate")
        revision = json.loads(self.cloud("revisions", "describe", candidate, "--format=json"))
        healthy = {c["type"] for c in revision["status"]["conditions"] if c["status"] == "True"}
        require({"Ready", "ContainerHealthy"} <= healthy, "Candidate startup probe failed")
        require(revision["spec"]["containers"][0]["image"] == image(self.env, key, digest),
                "Unexpected candidate digest")
        return candidate

    def route(self, key, revision):
        self.cloud("services", "update-traffic", "ododo-" + key, "--to-revisions=" + revision + "=100",
                   "--remove-tags=ododo-candidate")

    def migrate(self, manifest, phase):
        if "compatibility" not in manifest:
            require(phase in ("pre", "post"), "This server predates migrations")
            return
        print("Running migration phase", phase, flush=True)
        self.cloud("jobs", "update", "ododo-migrate", "--image=" + image(self.env, "server", manifest["images"]["server"]))
        self.cloud("jobs", "execute", "ododo-migrate", "--args=" + phase, "--wait")


def verify(data):
    host = "ododo.org" if data["environment"] == "production" else "staging.ododo.org"
    with tempfile.TemporaryDirectory() as out:
        manifest = Path(out, "release.json")
        manifest.write_text(json.dumps(data))
        env = dict(os.environ, ODODO_MANIFEST=str(manifest), SMOKE_URL="https://" + host,
                   SMOKE_HOSTED="1", SMOKE_OUT=out)
        sp.run([sys.executable, ROOT / "verify.py"], env=env, check=True)
        sp.run(["node", "packaging/web/smoke/smoke.mjs"], env=env, cwd=REPO, check=True)
        sp.run(["cargo", "run", "--locked", "-p", "apa-kan-admin", "--example", "verify_login"],
               env=env, cwd=REPO, check=True)


def rollout(run, archive, current, target, keys, rollback=False):
    old = {k: run.serving(k, current["images"][k]) for k in SERVICES}
    if "server" in keys and not rollback:
        run.migrate(target, "pre")
    candidates = {}
    for key in keys:
        print(f"Preparing {key} at {target['images'][key]} (currently {old[key]})", flush=True)
        candidates[key] = run.prepare(key, target["images"][key])
        require(run.serving(key, current["images"][key]) == old[key], "Traffic changed during preparation")
    switched = []
    try:
        for key in keys:
            switched.append(key)
            run.route(key, candidates[key])
        verify(target)
        if "server" in keys and not rollback:
            run.migrate(target, "post")
        archive.record(target)
    except BaseException:
        for key in reversed(switched):
            try:
                run.route(key, old[key])
                run.serving(key, current["images"][key])
            except Exception:
                print("URGENT: verify traffic for", key, old[key], file=sys.stderr)
        raise


def deploy_selection(run, archive, current, target, keys, rollback=False):
    previous = current.get("compatibility", LEGACY).get("bench_draft", 0)
    incoming = target.get("compatibility", LEGACY).get("bench_draft", 0)
    if incoming > previous and "web" in keys and "server" in keys:
        # Test and checkpoint the new reader with the old client first. If the
        # client fails later, restore web/admin without losing the new reader.
        reader, subset = select(current, target, "server", archive.floor())
        reader["delivery"] = dict(target["delivery"], service="server")
        rollout(run, archive, current, reader, subset, rollback)
        current = reader
        keys = tuple(key for key in keys if key != "server")
    rollout(run, archive, current, target, keys, rollback)


def main():
    env, mode, ref, selection = sys.argv[1:]
    require(env in ("staging", "production") and env == os.environ["ODODO_ENV"], "Wrong environment")
    archive = Archive(env).refresh()
    current = archive.current()
    run = Run(env)
    if mode in ("audit", "contract"):
        require(selection == "all" and ref == current["sources"]["server"]["sha"], "Confirm the live server SHA")
        run.serving("server", current["images"]["server"])
        if mode == "contract":
            epoch = current["compatibility"]["epoch"]
            require(epoch > 0, "No contract registered")
            key = f"floor/{epoch}/{ref}"
            if env == "production":
                require("contracts/" + ref in Archive("staging").refresh().names, "Contract must pass staging first")
            # Fail closed on interruption. Do not lower the rollback floor on retry.
            if key not in archive.names:
                archive.create(key, current)
            run.migrate(current, "contract")
            if "contracts/" + ref not in archive.names:
                archive.create("contracts/" + ref, current)
        else:
            run.migrate(current, mode)
        return
    if mode == "stage":
        require(env == "staging", "Only staging may build")
        source = build(archive, ref)
    elif mode == "promote":
        require(env == "production" and re.fullmatch("[0-9a-f]{40}", ref), "Expected a staging SHA")
        source = Archive("staging").refresh().get("verified/" + ref + ".json")
        require(source["sha"] == ref and all(source["sources"][k]["sha"] == ref for k in SERVICES),
                "Not a complete tested build")
    else:
        require(mode == "rollback" and re.fullmatch(r"[0-9]{20}-[0-9]+", ref), "Expected history ID")
        source = archive.get("history/" + ref + ".json")
    target, keys = select(current, source, selection, archive.floor())
    target["delivery"] = dict(operation=mode, service=selection, run=os.environ.get("GITHUB_RUN_ID"))
    if mode == "promote":
        copy_images(source, keys)
    deploy_selection(run, archive, current, target, keys, rollback=mode == "rollback")
    if mode == "stage" and selection == "all" and "verified/" + ref + ".json" not in archive.names:
        archive.create("verified/" + ref + ".json", target)


if __name__ == "__main__":
    main()
