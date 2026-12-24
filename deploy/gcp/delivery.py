"""Persistent delivery resources, owned by the same isolated environment stacks."""
import json
from synth import REGION, SERVICES, project_for, ref


def github(stack, resources):
    stack.add_override("provider.github", {"owner": "ramate-io"})
    for env in ("staging", "production"):
        settings = dict(repository="apa-kan", environment="ododo-" + env, can_admins_bypass=False,
                        deployment_branch_policy=dict(protected_branches=False, custom_branch_policies=True))
        if env == "production":
            settings["reviewers"] = [{"users": [79056955]}]
        resources.setdefault("github_repository_environment", {})[env] = settings
        resources.setdefault("github_repository_environment_deployment_policy", {})[env] = dict(
            repository="apa-kan", branch_pattern="main",
            environment=ref(f"github_repository_environment.{env}.environment"))


def configure_delivery(stack, resources, add, env, project, release):
    staging = env == "staging"
    if staging:
        github(stack, resources)
    for api in ("sts", "iamcredentials"):
        add("project_service", api, service=api + ".googleapis.com", disable_on_destroy=False)
    for name in ("deployer", "migrate"):
        add("service_account", name, account_id="ododo-" + name, display_name=f"Ododo {env} {name}",
            depends_on=["google_project_service.iam"])
    actor = "serviceAccount:" + ref("google_service_account.deployer.email")
    migrator = "serviceAccount:" + ref("google_service_account.migrate.email")
    pool = "ododo-github"
    add("iam_workload_identity_pool", "github", workload_identity_pool_id=pool,
        depends_on=["google_project_service.sts", "google_project_service.iamcredentials"])
    events = ["push", "workflow_dispatch"] if staging else ["workflow_run", "workflow_dispatch"]
    condition = " && ".join([
        "assertion.repository_id == '1414525119'", "assertion.repository_owner_id == '131487233'",
        "assertion.ref == 'refs/heads/main'",
        "assertion.workflow_ref == 'ramate-io/apa-kan/.github/workflows/ododo.yml@refs/heads/main'",
        f"assertion.environment == 'ododo-{env}'",
        f"assertion.event_name in {events}"])
    add("iam_workload_identity_pool_provider", "github",
        workload_identity_pool_id=ref("google_iam_workload_identity_pool.github.workload_identity_pool_id"),
        workload_identity_pool_provider_id="actions", attribute_condition=condition,
        attribute_mapping={"google.subject": "assertion.sub", "attribute.repository_id": "assertion.repository_id"},
        oidc={"issuer_uri": "https://token.actions.githubusercontent.com"})
    add("service_account_iam_member", "actions", service_account_id=ref("google_service_account.deployer.name"),
        role="roles/iam.workloadIdentityUser", member="principalSet://iam.googleapis.com/" +
        ref("google_iam_workload_identity_pool.github.name") + "/attribute.repository_id/1414525119")
    add("project_iam_member", "migration_sql", project=project, role="roles/cloudsql.client", member=migrator)
    secret = f"ododo-{env}-database-url"
    add("secret_manager_secret_iam_member", "migration_db", secret_id=secret, project=project,
        role="roles/secretmanager.secretAccessor", member=migrator)
    container = dict(image=f"{REGION}-docker.pkg.dev/{project}/ododo/server@{release['images']['server']}",
        command=["/usr/local/bin/ododo-migrate"], args=["pre"],
        resources={"limits": {"cpu": "1", "memory": "512Mi"}},
        volume_mounts=[{"name": "cloudsql", "mount_path": "/cloudsql"}],
        env=[dict(name="APAKAN_CHAIN_ID", value=f"ododo-{env}-v1"),
             dict(name="APA_KAN_DATABASE_URL", value_source={"secret_key_ref": {"secret": secret, "version": "1"}})])
    add("cloud_run_v2_job", "migration", name="ododo-migrate", location=REGION, deletion_protection=True,
        template=dict(parallelism=1, task_count=1, template=dict(containers=[container],
            service_account=ref("google_service_account.migrate.email"), timeout="1800s", max_retries=0,
            volumes=[dict(name="cloudsql", cloud_sql_instance={
                "instances": [ref("google_sql_database_instance.db.connection_name")]})])),
        depends_on=["google_project_service.run", "google_project_iam_member.migration_sql",
                    "google_secret_manager_secret_iam_member.migration_db"],
        lifecycle={"ignore_changes": ["template[0].template[0].containers[0].image", "client", "client_version"]})

    def role(key, permissions):
        add("project_iam_custom_role", key, role_id="ododo" + key.title(), title="Ododo " + key,
            project=project, permissions=permissions)
        return ref("google_project_iam_custom_role." + key + ".name")

    service_role = role("revision", ["run.services.get", "run.services.update", "run.revisions.get",
                                     "run.revisions.list"])
    for key in SERVICES:
        add("cloud_run_v2_service_iam_member", "deploy_" + key,
            name=ref(f"google_cloud_run_v2_service.{key}.name"), location=REGION, role=service_role, member=actor)
    job_role = role("migration", ["run.jobs.get", "run.jobs.update", "run.jobs.run",
                                  "run.jobs.runWithOverrides", "run.executions.get", "run.executions.list"])
    add("cloud_run_v2_job_iam_member", "execute", name=ref("google_cloud_run_v2_job.migration.name"),
        location=REGION, member=actor, role=job_role)
    perms = ["run.operations.get", "run.locations.list", "compute.globalAddresses.get",
             "resourcemanager.projects.get", "serviceusage.services.use"]
    if staging:
        perms.extend(["cloudbuild.builds.create", "cloudbuild.builds.get"])
        add("storage_bucket_iam_member", "source_metadata", bucket=project+"-sources",
            role=role("source", ["storage.buckets.get"]), member=actor)
        add("storage_bucket_iam_member", "upload", bucket=project+"-sources",
            role="roles/storage.objectCreator", member=actor)
    add("project_iam_member", "release", project=project, role=role("release", perms), member=actor)
    for key in (*SERVICES, "migrate", *(["builder"] if staging else [])):
        account = (f"projects/{project}/serviceAccounts/ododo-builder@{project}.iam.gserviceaccount.com"
                   if key == "builder" else ref(f"google_service_account.{key}.name"))
        add("service_account_iam_member", "use_" + key, service_account_id=account,
            role="roles/iam.serviceAccountUser", member=actor)
    add("artifact_registry_repository_iam_member", "deploy", location=REGION, repository="ododo",
        role="roles/artifactregistry.reader" if staging else "roles/artifactregistry.writer", member=actor)
    bucket = project + "-releases"
    add("storage_bucket", "releases", name=bucket, location=REGION, uniform_bucket_level_access=True,
        public_access_prevention="enforced", versioning={"enabled": True}, lifecycle={"prevent_destroy": True})
    archive = ref("google_storage_bucket.releases.name")
    add("storage_bucket_object", "initial", bucket=archive, name="history/00000000000000000000-0.json",
        content=json.dumps(release, sort_keys=True), lifecycle={"ignore_changes": ["content"], "prevent_destroy": True})
    for access in ("objectCreator", "objectViewer"):
        add("storage_bucket_iam_member", access, bucket=archive, role="roles/storage." + access, member=actor)
    if not staging:
        source = project_for("staging")
        add("storage_bucket_iam_member", "tested", bucket=source+"-releases",
            role="roles/storage.objectViewer", member=actor)
        add("artifact_registry_repository_iam_member", "tested", project=source,
            location=REGION, repository="ododo", role="roles/artifactregistry.reader", member=actor)
