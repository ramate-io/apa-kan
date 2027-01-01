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
import urllib.request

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


def access_format(manifest):
    return manifest.get("compatibility", {}).get("admin_access", 0)


ACCESS_V1 = dict(LEGACY, admin_access=1, bench_draft=1)
DEVELOPED = dict(ACCESS_V1, rules=3, projection=4, bench_draft=2)


OWNED = dict(DEVELOPED, projection=5, bench_draft=3)
RANKED = dict(OWNED, ranked=1)
PACKS = dict(RANKED, random_packs=1)
J7 = dict(PACKS, rules=6, projection=7)


def transition(old, new):
    return ((old, new) in ((PACKS, J7), (ACCESS_V1, DEVELOPED), (ACCESS_V1, OWNED), (DEVELOPED, OWNED))
            or (old in (ACCESS_V1, DEVELOPED, OWNED) and new == RANKED))


def select(current, source, selection, floor, *, developed=False):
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
    if developed:
        require(selection == "all" and transition(old, new),
                "Expected a complete, supported Developed transition")
        require(all(source.get("sources", {}).get(k, source)["sha"] == source["sha"] for k in SERVICES),
                "Mixed source in Developed transition")
        old = new
    for key in ("transaction", "rules", "api"):
        require(old[key] == new[key], f"Explicit {key} transition required")
    require(old["projection"] == new["projection"], "Explicit projection transition required")
    # Pre-ranked servers can replay the board, but cannot enforce reserved
    # seats, timeouts or rating settlements on new signed games.
    require(old.get("ranked", 0) == new.get("ranked", 0), "Explicit ranked transition required")
    # Orders, payment reconciliation and receipts must agree on the same
    # draw format. Old writers omit both the pool and settled draws.
    if new.get("random_packs", 0) != old.get("random_packs", 0):
        require(not old.get("random_packs") and new.get("random_packs") == 1,
                "Cannot downgrade the random pack reader")
        require(selection == "all" and all(
            source.get("sources", {}).get(k, source)["sha"] == source["sha"] for k in SERVICES
        ), "Upgrade all random pack readers together")
    if access_format(source) != access_format(current) and selection != "web":
        require(access_format(current) == 0 and access_format(source) == 1,
                "Cannot downgrade the signed Access reader")
        require(selection == "all", "Upgrade the Access API and admin together")
        require(old.get("bench_draft", 0) == new.get("bench_draft", 0),
                "Complete the bench upgrade before Access")
    result = copy.deepcopy(current)
    if "admin" in keys:
        require(not current.get("browser_signer") or source.get("browser_signer") == 1,
                "Cannot restore the server-side signing panel")
        if source.get("browser_signer") == 1:
            result["browser_signer"] = 1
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
                        browser_signer=1, compatibility=COMPAT), "staging")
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

    def live_image(self, key):
        active = [t["revisionName"] for t in self.service(key)["traffic"] if t.get("percent") == 100]
        require(len(active) == 1, "Unexpected traffic split")
        revision = json.loads(self.cloud("revisions", "describe", active[0], "--format=json"))
        return active[0], revision["spec"]["containers"][0]["image"]

    def serving(self, key, digest):
        revision, actual = self.live_image(key)
        require(actual == image(self.env, key, digest),
                "Live revision differs from release history")
        return revision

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

    def check_access_config(self, owner):
        service = json.loads(self.cloud("services", "describe", "ododo-server", "--format=json"))
        container = service["spec"]["template"]["spec"]["containers"][0]
        env = {v["name"]: v.get("value") for v in container["env"]}
        require(env.get("APA_KAN_ADMIN_ACCOUNT") == owner, "Unexpected administrator pin")
        require(env.get("APA_KAN_ALLOW_FIRST_ADMIN") == "0", "First-login bootstrap must be disabled")
        require(env.get("APAKAN_CHAIN_ID") == f"ododo-{self.env}-v1", "Unexpected chain ID")

    def public_operator(self):
        host = "api.ododo.org" if self.env == "production" else "api.staging.ododo.org"
        with urllib.request.urlopen("https://" + host + "/v1/ledger", timeout=30) as response:
            info = json.load(response)
        require(info["chain"] == f"ododo-{self.env}-v1" and info["backend"] == "postgres",
                "Wrong ledger for Access transition")
        require(re.fullmatch("[a-f0-9]{64}", info["operator"]), "Invalid public operator ID")
        return info["operator"]

    def migrate(self, manifest, phase, *args):
        if "compatibility" not in manifest:
            require(phase in ("pre", "post"), "This server predates migrations")
            return
        print("Running migration phase", phase, flush=True)
        self.cloud("jobs", "update", "ododo-migrate", "--image=" + image(self.env, "server", manifest["images"]["server"]))
        self.cloud("jobs", "execute", "ododo-migrate", "--args=" + ",".join((phase, *args)), "--wait")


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


def activate_access(run, archive, current, target, *, developed=False):
    """The first owner login may append a grant as soon as the API receives traffic.
    Once routing starts, finish forward instead of restoring an incompatible reader.
    An interrupted attempt may resume only the recorded digests on the same base.
    """
    key = ("developed/" if developed else "access/") + target["sha"] + ".json"
    retry = key in archive.names
    if retry:
        saved = archive.get(key)
        require(saved["images"] == target["images"] and saved["before"] == current["images"],
                "Access retry does not match recorded transition")
        operator = saved["operator"]
        require(run.public_operator() == operator, "Operator changed during Access rollout")
    else:
        operator = run.public_operator()
    owner = current["admin_account"]
    require(re.fullmatch("[a-f0-9]{64}", owner), "Invalid public admin ID")
    run.check_access_config(owner)
    pending = {}
    for service in ORDER:
        revision, actual = run.live_image(service)
        if retry and actual == image(run.env, service, target["images"][service]):
            continue
        require(actual == image(run.env, service, current["images"][service]),
                "Unexpected live image during Access rollout")
        pending[service] = revision
    run.migrate(target, "pre")
    if developed:
        run.migrate(target, "developed-check", owner, operator)
        run.migrate(target, "audit")
    else:
        run.migrate(target, "access-check", owner, operator)
    candidates = {k: run.prepare(k, target["images"][k]) for k in pending}
    for k, revision in pending.items():
        require(run.serving(k, current["images"][k]) == revision, "Traffic changed during preparation")
    if not retry:
        archive.create(key, dict(target, before=current["images"], operator=operator))
    for service, candidate in candidates.items():
        run.route(service, candidate)
        if service == "server":
            require(run.public_operator() == operator, "Operator changed during Access rollout")
    require(run.public_operator() == operator, "Operator changed during Access rollout")
    verify(target)
    run.migrate(target, "post")
    archive.record(target)


def deploy_selection(run, archive, current, target, keys, rollback=False):
    if transition(current.get("compatibility"), target.get("compatibility")):
        require(keys == ORDER and not rollback, "Developed requires all services")
        return activate_access(run, archive, current, target, developed=True)
    if access_format(target) > access_format(current):
        require(keys == ORDER and not rollback, "First Access deployment requires a complete release")
        return activate_access(run, archive, current, target)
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
    changing = transition(current.get("compatibility"), source.get("compatibility"))
    # A follow-up candidate on staging can be explicitly re-certified if
    # production has not transitioned yet. The entire preflight must run.
    certify = (env == "staging" and mode == "stage" and os.environ.get("ODODO_CUTOVER") == "developed"
               and current.get("compatibility") == source.get("compatibility") == RANKED)
    if changing or certify:
        # Only a manual, SHA-bound staging run can authorize a first transition.
        # Production also needs the corresponding verified record and environment review.
        if env == "staging":
            require(mode == "stage" and os.environ.get("ODODO_CUTOVER") == "developed"
                    and os.environ.get("GITHUB_EVENT_NAME") == "workflow_dispatch"
                    and command("git", "rev-parse", "HEAD") == ref == source["sha"],
                    "Explicit Developed staging review required")
        else:
            require(mode == "promote" and source.get("delivery", {}).get("transition") == "developed",
                    "Missing reviewed staging transition")
    target, keys = select(current, source, selection, archive.floor(), developed=changing)
    target["delivery"] = dict(operation=mode, service=selection, run=os.environ.get("GITHUB_RUN_ID"))
    if changing or certify:
        target["delivery"]["transition"] = "developed"
    if mode == "promote":
        copy_images(source, keys)
    if certify:
        require(keys == ORDER and all(target["sources"][k]["sha"] == ref for k in SERVICES),
                "Re-certification requires the complete staging build")
        verified = "verified/" + ref + ".json"
        if verified in archive.names:
            prior = archive.get(verified)
            require(prior["images"] == target["images"]
                    and prior.get("delivery", {}).get("transition") == "developed",
                    "Immutable staging record already exists. Review a new commit.")
            if current["images"] == target["images"]:
                verify(target)
                return
            raise ValueError("Already certified. Review a new commit to stage again.")
        activate_access(run, archive, current, target, developed=True)
    else:
        deploy_selection(run, archive, current, target, keys, rollback=mode == "rollback")
    if mode == "stage" and selection == "all" and "verified/" + ref + ".json" not in archive.names:
        archive.create("verified/" + ref + ".json", target)


if __name__ == "__main__":
    main()
