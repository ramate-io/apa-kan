"""Release resources. Accept public IDs and digest references only."""
import re
from payments import configure_payments, mount
from synth import REGION, OWNER, SERVICES, ref


def configure(add, env, project, hosts, release, api_member):
    if release["project"] != project or release["environment"] != env:
        raise ValueError("Wrong release for environment")
    if not re.fullmatch("[a-f0-9]{64}", release["admin_account"]):
        raise ValueError("Invalid admin public ID")
    secrets = {k: f"ododo-{env}-{k}" for k in ("admin-seed", "operator-seed", "database-url")}
    for key, name in secrets.items():
        add("secret_manager_secret_iam_member", key, secret_id=name, project=project,
            role="roles/secretmanager.secretAccessor",
            member="user:" + OWNER if key == "admin-seed" else api_member)
    add("secret_manager_secret_iam_member", "admin_metadata", secret_id=secrets["admin-seed"],
        project=project, role="roles/secretmanager.viewer", member="user:" + OWNER)
    game, api = "https://" + hosts["web"], "https://" + hosts["server"]
    config = {
        "web": {"APAKAN_API_URL": api, "APAKAN_PUBLIC_URL": game},
        "admin": {"ADMIN_PORT": "3000", "APA_KAN_SERVER_URL": api},
        "server": {"APAKAN_CORS_ORIGINS": game, "APAKAN_CHAIN_ID": f"ododo-{env}-v1",
                   "APA_KAN_ADMIN_ACCOUNT": release["admin_account"], "APA_KAN_ALLOW_FIRST_ADMIN": "0"}
    }
    versions = configure_payments(add, env, project, api_member, config["server"])
    for key in SERVICES:
        digest = release["images"][key]
        if not re.fullmatch("sha256:[a-f0-9]{64}", digest):
            raise ValueError("Expected an immutable image digest")
        variables = [dict(name=k, value=v) for k, v in config[key].items()]
        if key in release.get("restart", {}):
            marker = release["restart"][key]
            if not re.fullmatch("[0-9]{1,12}", marker):
                raise ValueError("Expected numeric restart marker")
            variables.append(dict(name="ODODO_RESTART", value=marker))
        container = dict(image=f"{REGION}-docker.pkg.dev/{project}/ododo/{key}@{digest}",
            ports={"container_port": 3000 if key == "admin" else 8080}, env=variables,
            resources={"limits": {"cpu": "1", "memory": "512Mi"}, "cpu_idle": True})
        template = dict(service_account=ref(f"google_service_account.{key}.email"),
            scaling={"min_instance_count": 0, "max_instance_count": 1},
            containers=[container], max_instance_request_concurrency=40, timeout="60s")
        dependencies = ["google_project_service.run", "google_project_service.iap"]
        if key == "server":
            for name, secret in (("APA_KAN_DATABASE_URL", "database-url"),
                                 ("APAKAN_OPERATOR_SEED", "operator-seed")):
                variables.append(dict(name=name, value_source={"secret_key_ref":
                    {"secret": secrets[secret], "version": "1"}}))
                dependencies.append("google_secret_manager_secret_iam_member." + secret)
            dependencies.extend(["google_sql_database.app", "google_project_iam_member.sql"])
            # Cloud Run normalizes the special Cloud SQL volume to the end.
            # Match that order so a second plan leaves the revision untouched.
            template["volumes"], container["volume_mounts"] = [], []
            mount(template, container, dependencies, versions)
            template["volumes"].append({"name": "cloudsql", "cloud_sql_instance":
                {"instances": [ref("google_sql_database_instance.db.connection_name")]}})
            container["volume_mounts"].append({"name": "cloudsql", "mount_path": "/cloudsql"})
            container["startup_probe"] = dict(http_get={"path": "/health", "port": 8080},
                                              failure_threshold=20, period_seconds=5, timeout_seconds=3)
        add("cloud_run_v2_service", key, name="ododo-" + key, location=REGION,
            ingress="INGRESS_TRAFFIC_INTERNAL_LOAD_BALANCER", default_uri_disabled=True,
            invoker_iam_disabled=key != "admin", iap_enabled=key == "admin",
            deletion_protection=True, template=template, depends_on=dependencies,
            **({"lifecycle": {"ignore_changes": [
                "template[0].containers[0].image", "template[0].revision", "traffic", "client", "client_version"
            ]}} if env in ("staging", "production") else {}))
    admin = ref("google_cloud_run_v2_service.admin.name")
    add("cloud_run_v2_service_iam_member", "iap", name=admin, location=REGION,
        role="roles/run.invoker", member="serviceAccount:service-" +
        ref("data.google_project.current.number") + "@gcp-sa-iap.iam.gserviceaccount.com")
    add("iap_web_cloud_run_service_iam_member", "owner", location=REGION,
        cloud_run_service_name=admin, role="roles/iap.httpsResourceAccessor", member="user:" + OWNER)


def fresh_revisions(config, changes):
    """Release only revision names whose underlying templates must change.

    An ignored name prevents drift after GitHub deploys an image. Reusing it
    for different settings would mutate an immutable Cloud Run revision.
    """
    updated = []
    for item in changes.get("resource_changes", []):
        if item["type"] != "google_cloud_run_v2_service":
            continue
        change = item["change"]
        if change["actions"] != ["update"] or change["before"]["template"] == change["after"]["template"]:
            continue
        service = config["resource"][item["type"]][item["name"]]
        ignored = service.get("lifecycle", {}).get("ignore_changes", [])
        if "template[0].revision" in ignored:
            ignored.remove("template[0].revision")
            updated.append(item["name"])
    return updated
