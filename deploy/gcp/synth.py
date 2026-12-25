"""Synthesize isolated CDKTN roots. Never accept project or backend overrides."""
import json
import os
import re
import shutil
from pathlib import Path


ROOT = Path(__file__).resolve().parent
REGION = "us-central1"
OWNER = "liam@ramate.io"
ZONE_PROJECT = "fair-sandbox-518703-m3"
SERVICES = ("web", "server", "admin")


def project_for(env):
    if not re.fullmatch(r"[a-z](?:[a-z0-9-]{0,11}[a-z0-9])?", env or ""):
        raise ValueError("Set ODODO_ENV to a lowercase DNS label of 1–13 characters")
    if env in {"api", "admin", "www"}:
        raise ValueError("Reserved production hostname")
    return f"ododo-{env}-970923"


def ref(path):
    return "${" + path + "}"


def synth(env, release=None):
    from cdktn import App, GcsBackend, TerraformStack
    project = project_for(env)
    out = ROOT / ".out" / env
    out.mkdir(parents=True, exist_ok=True)
    app = App(outdir=str(out))
    stack = TerraformStack(app, env)
    GcsBackend(stack, bucket=project + "-state", prefix=f"ododo/{env}")
    stack.add_override("provider", {"google": {"project": project, "region": REGION,
        "user_project_override": True, "billing_project": project}})
    stack.add_override("data", {"google_project": {"current": {"project_id": project}}})
    resources = {}

    def add(kind, key, **config):
        resources.setdefault("google_" + kind, {})[key] = config
        return ref(f"google_{kind}.{key}.id")

    domain = "ododo.org" if env == "production" else env + ".ododo.org"
    hosts = {"web": domain, "server": "api." + domain, "admin": "admin." + domain}
    for api in ("compute", "run", "iam", "secretmanager", "iap", "sqladmin", "dns",
                "artifactregistry", "billingbudgets", "cloudbuild", "logging"):
        add("project_service", api, service=api + ".googleapis.com", disable_on_destroy=False)
    if env != "staging":
        add("artifact_registry_repository", "images", location=REGION,
            repository_id="ododo", format="DOCKER", docker_config={"immutable_tags": True},
            depends_on=["google_project_service.artifactregistry"])
    for key in SERVICES:
        add("service_account", key, account_id="ododo-" + key,
            display_name=f"Ododo {env} {key}", depends_on=["google_project_service.iam"])
    add("sql_database_instance", "db", name="ododo-pg", region=REGION,
        database_version="POSTGRES_16", deletion_protection=True,
        depends_on=["google_project_service.sqladmin"], lifecycle={"prevent_destroy": True},
        settings={"tier": "db-f1-micro", "edition": "ENTERPRISE", "disk_size": 10,
                  "disk_autoresize_limit": 20, "disk_type": "PD_SSD",
                  "availability_type": "ZONAL", "deletion_protection_enabled": True,
                  "backup_configuration": {"enabled": True, "start_time": "07:00",
                    "point_in_time_recovery_enabled": True, "transaction_log_retention_days": 3,
                    "backup_retention_settings": {"retained_backups": 7}},
                  "ip_configuration": {"ipv4_enabled": True, "ssl_mode": "ENCRYPTED_ONLY"},
                  "connector_enforcement": "REQUIRED"})
    add("sql_database", "app", name="ododo", instance=ref("google_sql_database_instance.db.name"),
        lifecycle={"prevent_destroy": True})
    api_member = "serviceAccount:" + ref("google_service_account.server.email")
    add("project_iam_member", "sql", project=project, role="roles/cloudsql.client", member=api_member)
    address = add("compute_global_address", "https", name="ododo-https",
                  depends_on=["google_project_service.compute"])
    cert = add("compute_managed_ssl_certificate", "tls", name="ododo-tls",
               managed={"domains": list(hosts.values())}, depends_on=["google_project_service.compute"])
    for key, host in hosts.items():
        add("dns_record_set", key, project=ZONE_PROJECT, managed_zone="ododo-org",
            name=host + ".", type="A", ttl=300, rrdatas=[ref("google_compute_global_address.https.address")],
            depends_on=["google_project_service.dns"])
    # One sender domain is shared. Only the production stack owns its records.
    if env == "production":
        records = {
            "resend._domainkey": ("TXT", '"p=MIGfMA0GCSqGSIb3DQEBAQUAA4GNADCBiQKBgQDHY91bx20y7wFU7qDaWNj3ewiUqoq6YOFatOQvZCuiUFp26YTfKvUwaqqFCTCOPSZFi7R7zs291oqDvLfCj0b1K5Vw+283dECoQHjs5SHKHMbTjAoyi+FDkuMOVZ+9c9boleclx5MNAvP0cJ+TS4Oj8x+jxlappJynTdrSfHO8pQIDAQAB"'),
            "send": ("CNAME", "send.forge.rmta.net."),
            "rsend": ("CNAME", "rsend.forge.rmta.net."),
        }
        for label, (kind, value) in records.items():
            add("dns_record_set", "mail_" + label.split(".")[0], project=ZONE_PROJECT,
                managed_zone="ododo-org", name=label + ".mail.ododo.org.", type=kind,
                ttl=300, rrdatas=[value], depends_on=["google_project_service.dns"])
    # Start TLS provisioning with empty backends. No request can reach a service yet.
    backends = {}
    for key in SERVICES:
        config = {}
        if release:
            config["backend"] = [{"group": add("compute_region_network_endpoint_group", key,
                name="ododo-" + key, region=REGION, network_endpoint_type="SERVERLESS",
                cloud_run={"service": ref(f"google_cloud_run_v2_service.{key}.name")})}]
        backends[key] = add("compute_backend_service", key, name="ododo-" + key,
            protocol="HTTP", load_balancing_scheme="EXTERNAL_MANAGED",
            depends_on=["google_project_service.compute"], **config)
    url_map = add("compute_url_map", "routing", name="ododo-routing",
        default_service=backends["web"],
        host_rule=[{"hosts": [hosts[k]], "path_matcher": k} for k in ("admin", "server")],
        path_matcher=[{"name": k, "default_service": backends[k]} for k in ("admin", "server")])
    proxy = add("compute_target_https_proxy", "https", name="ododo-https", url_map=url_map,
                ssl_certificates=[cert])
    add("compute_global_forwarding_rule", "https", name="ododo-https", ip_address=address,
        target=proxy, port_range="443", load_balancing_scheme="EXTERNAL_MANAGED")
    if release:
        from services import configure
        configure(add, env, project, hosts, release, api_member)
        if env in ("staging", "production"):
            from delivery import configure_delivery
            configure_delivery(stack, resources, add, env, project, release)
    stack.add_override("resource", resources)
    app.synth()
    directory = out / "stacks" / env
    shutil.copy(ROOT / "module/providers.tf", directory)
    shutil.copy(ROOT / ".terraform.lock.hcl", directory)
    return directory


if __name__ == "__main__":
    environment = os.environ.get("ODODO_ENV")
    project_for(environment)
    manifest = ROOT / "releases" / (environment + ".json")
    print(synth(environment, json.loads(manifest.read_text()) if manifest.exists() else None))
