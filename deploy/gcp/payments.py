"""The stage determines money authority. Only nonsecret settings enter the plan."""
import re

# Add a verified account ID and pinned Secret Manager versions after provisioning.
# Empty enrollment disables payments without a dependency on credential availability.
ENROLLMENT = {}
SECRETS = ("stripe-key", "stripe-webhook")


def configure_payments(add, env, project, api_member, config):
    if env not in ("production", "staging"):
        return {}
    names = {}
    for key in SECRETS:
        name = f"ododo-{env}-{key}"
        names[key] = name
        add("secret_manager_secret", key, project=project, secret_id=name,
            replication={"auto": {}}, lifecycle={"prevent_destroy": True},
            depends_on=["google_project_service.secretmanager"])
        add("secret_manager_secret_iam_member", key, project=project, secret_id=name,
            role="roles/secretmanager.secretAccessor", member=api_member,
            depends_on=["google_secret_manager_secret." + key])
    entry = ENROLLMENT.get(env)
    if not entry:
        return {}
    account, api_version, webhook_version, purchases = entry
    if not re.fullmatch(r"acct_[a-zA-Z0-9]{12,64}", account) or type(purchases) is not bool:
        raise ValueError("Expected the verified account ID and purchase switch")
    if any(type(version) is not int or version < 1 for version in (api_version, webhook_version)):
        raise ValueError("Pin secret versions")
    config.update(ODODO_ENV=env, ODODO_PAYMENT_MODE="live" if env == "production" else "sandbox",
                  ODODO_API_ORIGIN=config["APAKAN_CORS_ORIGINS"].replace("https://", "https://api."),
                  ODODO_STRIPE_ACCOUNT=account, ODODO_PURCHASES="1" if purchases else "0")
    return {key: (names[key], str(version)) for key, version in zip(SECRETS, (api_version, webhook_version))}


def mount(template, container, dependencies, versions):
    for key, (name, version) in versions.items():
        template["volumes"].append({"name": key, "secret": {
            "secret": name, "items": [{"path": "value", "version": version}]}})
        container["volume_mounts"].append({"name": key, "mount_path": "/var/run/ododo/" + key})
        dependencies.append("google_secret_manager_secret_iam_member." + key)
