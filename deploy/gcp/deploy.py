"""Generate a saved plan, then apply only that reviewed plan from the same environment."""
import hashlib
import json
import os
import subprocess as sp
import sys

from synth import project_for, ROOT, synth
from services import fresh_revisions

env = os.environ.get("ODODO_ENV")
project = project_for(env)
if len(sys.argv) != 2 or sys.argv[1] not in ("plan", "apply"):
    raise SystemExit("Usage: ODODO_ENV=<name> python deploy.py plan|apply")
if any(k in os.environ for k in ("TF_DATA_DIR", "TF_WORKSPACE", "TF_CLI_ARGS",
        "TF_CLI_ARGS_init", "TF_CLI_ARGS_apply", "TF_CLI_ARGS_plan")):
    raise SystemExit("Unset Terraform workspace, data directory and CLI overrides")
os.environ.update(CLOUDSDK_CORE_PROJECT=project, GOOGLE_CLOUD_QUOTA_PROJECT=project)


def cloud(*args):
    return json.loads(sp.check_output(["gcloud", *args, "--format=json", "--quiet"]))


info = cloud("projects", "describe", project)
if info["projectId"] != project or info["parent"] != {"type": "organization", "id": "97092360193"}:
    raise SystemExit("Unexpected project or organization")
bucket = cloud("storage", "buckets", "describe", f"gs://{project}-state", "--raw")
iam = bucket["iamConfiguration"]
if (str(bucket["projectNumber"]) != str(info["projectNumber"]) or
        not bucket["versioning"]["enabled"] or not iam["uniformBucketLevelAccess"]["enabled"]
        or iam["publicAccessPrevention"] != "enforced"):
    raise SystemExit("Wrong or unprotected state bucket")

release = ROOT / "releases" / f"{env}.json"
directory = synth(env, json.loads(release.read_text()) if release.exists() else None)
cached = directory / ".terraform/terraform.tfstate"
if cached.exists():
    backend = json.loads(cached.read_text())["backend"]
    if (backend["type"], backend["config"]["bucket"], backend["config"]["prefix"]) != (
            "gcs", project + "-state", "ododo/" + env):
        raise SystemExit("Backend mismatch. Inspect the working directory before proceeding.")


def tofu(*args, capture=False):
    return sp.run(["tofu", *args], cwd=directory, check=True,
                  stdout=sp.PIPE if capture else None).stdout


tofu("init", "-input=false", "-lockfile=readonly", "-no-color")
if tofu("workspace", "show", capture=True).strip() != b"default":
    raise SystemExit("Use the default workspace within each isolated backend")
checksum = hashlib.sha256((directory / "cdk.tf.json").read_bytes() +
                          (directory / "providers.tf").read_bytes()).hexdigest()
stamp = directory / "review.sha256"
if sys.argv[1] == "plan":
    stamp.unlink(missing_ok=True)
    tofu("validate", "-no-color")
    def plan():
        tofu("plan", "-lock-timeout=60s", "-input=false", "-no-color", "-out=release.plan")
        return json.loads(tofu("show", "-json", "release.plan", capture=True))

    changes = plan()
    path = directory / "cdk.tf.json"
    original = path.read_bytes()
    config = json.loads(original)
    changed = fresh_revisions(config, changes)
    if changed:
        print("Replanning with fresh Cloud Run names for", ", ".join(changed), flush=True)
        try:
            path.write_text(json.dumps(config))
            changes = plan()
        finally:
            path.write_bytes(original)
    # Review and apply the saved final plan only. The checksum binds both the
    # original stack definition and the final executable plan.
    for change in changes.get("resource_changes", []):
        actions = change["change"]["actions"]
        if "delete" in actions and not (actions == ["delete"] and change["address"] in {
            "google_iap_web_cloud_run_service_iam_member.owner",
            "google_cloud_run_v2_service_iam_member.iap",
            # Stops managing the old API. Never disable a project API here.
        } or actions == ["delete"] and change["address"] == "google_project_service.iap"
                and change["change"]["before"].get("disable_on_destroy") is False):
            raise SystemExit("Refusing a destructive plan: " + change["address"])
        if change["type"] == "google_dns_record_set" and actions == ["create"]:
            record = change["change"]["after"]
            if cloud("dns", "record-sets", "list", "--zone=" + record["managed_zone"],
                     "--project=" + record["project"], "--name=" + record["name"],
                     "--filter=type=(A AAAA CNAME)"):
                raise SystemExit("DNS record already exists: " + record["name"])
    stamp.write_text(checksum + hashlib.sha256((directory / "release.plan").read_bytes()).hexdigest())
else:
    if stamp.read_text() != checksum + hashlib.sha256((directory / "release.plan").read_bytes()).hexdigest():
        raise SystemExit("Configuration changed. Review a new plan.")
    # Never expose the old key-collecting panel, even with a saved plan.
    if release.exists() and env in ("staging", "production"):
        from rollout import Archive, Run
        live = Archive(env).refresh().current()
        if live.get("browser_signer") != 1:
            raise SystemExit("Deploy the browser signing panel first.")
        Run(env).serving("admin", live["images"]["admin"])
    tofu("apply", "-lock-timeout=60s", "-input=false", "-no-color", "release.plan")
    stamp.unlink()
