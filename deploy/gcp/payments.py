"""The stage determines money authority. Only nonsecret settings enter the plan."""


# Add the version of the verified account ID and pinned Secret Manager versions after provisioning.
# Empty enrollment disables payments without a dependency on credential availability.
ENROLLMENT = {"staging": (1, 1, 1, True), "production": (1, 1, 1, True)}
SECRETS = ("stripe-account", "stripe-key", "stripe-webhook")
MAIL = {"staging": (1, 1), "production": (1, 1)}
MAIL_SECRETS = ("resend-key", "mail-secret")


def configure_payments(add, env, project, api_member, config):
    if env not in ("production", "staging"):
        return {}
    names = {}
    for key in SECRETS + MAIL_SECRETS:
        name = f"ododo-{env}-{key}"
        names[key] = name
        add("secret_manager_secret", key, project=project, secret_id=name,
            replication={"auto": {}}, lifecycle={"prevent_destroy": True},
            depends_on=["google_project_service.secretmanager"])
        add("secret_manager_secret_iam_member", key, project=project, secret_id=name,
            role="roles/secretmanager.secretAccessor", member=api_member,
            depends_on=["google_secret_manager_secret." + key])
    mounts = {}
    def pin(keys, versions):
        if len(keys) != len(versions) or any(type(v) is not int or v < 1 for v in versions):
            raise ValueError("Pin secret versions")
        mounts.update({key: (names[key], str(v)) for key, v in zip(keys, versions)})
    if env in MAIL:
        pin(MAIL_SECRETS, MAIL[env])
        config.update(ODODO_HOSTED_MAIL="resend", APAKAN_MAIL_FROM="accounts@mail.ododo.org")
    entry = ENROLLMENT.get(env)
    if not entry:
        return mounts
    account, api_version, webhook_version, purchases = entry
    if type(purchases) is not bool:
        raise ValueError("Expected the verified account ID and purchase switch")
    pin(SECRETS, (account, api_version, webhook_version))
    config.update(ODODO_ENV=env, ODODO_PAYMENT_MODE="live" if env == "production" else "sandbox",
                  ODODO_API_ORIGIN=config["APAKAN_CORS_ORIGINS"].replace("https://", "https://api."),
                  ODODO_PURCHASES="1" if purchases else "0")
    return mounts


def mount(template, container, dependencies, versions):
    for key, (name, version) in versions.items():
        template["volumes"].append({"name": key, "secret": {
            "secret": name, "items": [{"path": "value", "version": version}]}})
        container["volume_mounts"].append({"name": key, "mount_path": "/var/run/ododo/" + key})
        dependencies.append("google_secret_manager_secret_iam_member." + key)
