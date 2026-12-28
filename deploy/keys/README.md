# Ododo application keys

Run this once per environment from a trusted checkout with the locked Rust toolchain, OpenSSL, Bash and the authenticated Google Cloud CLI. Enable Secret Manager in the target project first. The provisioning identity needs permission to create secrets, add their initial versions and read metadata. It does not need permission to read secret values.

```bash
TF_VAR_admin_account=$(deploy/keys/provision.sh "$PROJECT_ID" "$ENVIRONMENT") || exit 1
export TF_VAR_admin_account
```

The script creates two independent 32-byte seeds per environment using OpenSSL. It pipes the hex values into Google Secret Manager without writing a key file. The signing helper prints the public account ID derived by the same Rust code the admin panel uses. Only this public ID goes into the secret annotation, standard output and OpenTofu. Subsequent runs check the status of version 1 and read the public annotation. If a previous attempt left an empty secret or disabled version, investigate before retrying. The script never overwrites an identity.

| Secret in the target project | Who uses version 1 |
| --- | --- |
| `ododo-ENVIRONMENT-admin-seed` | The named human admin uses this key to sign in to the admin panel. Neither service needs permission to fetch it. |
| `ododo-ENVIRONMENT-operator-seed` | The API service receives it as `APAKAN_OPERATOR_SEED`. Keep it stable for the life of the ledger. |

## First registration on a new ledger

Recovery cannot register a new owner. After deploying a fresh API, use the owner’s trusted workstation to run the following once from the repository root. This reads the deployment-generated seed privately and sends only a signed registration for the pinned account. Existing environments need no action. The owner’s first verified login still activates the pinned grant.

```bash
bash deploy/keys/register-owner.sh "$ODODO_ENV"
```

## Handing over owner access

An administrator is an Ododo account with a grant. The original owner seed was generated independently of any personal player account. For additional administrators, [grant access to their existing account ID](../README.md#access-in-ododo-admin). Never share the owner seed.

The 64 hexadecimal characters and the 24 recovery words encode the same 32-byte secret seed. Both can reconstruct the signing key. The public account ID is also 64 hexadecimal characters. Share only the value marked **Public account ID**.

1. Grant the intended owner Secret Manager Secret Accessor on the **admin secret only**. A Google identity used for infrastructure deployment is separate from an Ododo signing identity.
2. Have the owner open `https://console.cloud.google.com/security/secret-manager/secret/ododo-ENVIRONMENT-admin-seed/versions?project=PROJECT_ID` with their own Google account, substituting the actual environment and project. Select **View secret value** on version 1. If needed, grant read-only metadata access to that secret for the console.
3. Sign in through the intended HTTPS admin hostname. Select **Use recovery words or a seed** and enter the 64 hexadecimal characters. The browser signs locally and submits a signed challenge. Never enter this key into the game client, a chat, an issue, a CI variable or a command line. Clear the clipboard afterwards.
4. Check that the API pins `APA_KAN_ADMIN_ACCOUNT` to the public ID and sets `APA_KAN_ALLOW_FIRST_ADMIN=0`. The admin role is persisted on first successful sign-in. Removing the bootstrap ID alone does not revoke that stored role. For access removal, revoke the departing owner's secret permissions, remove their application role and invalidate existing sessions.

Back up both identities in the owner's approved secure vault. Replacing or deleting a secret can permanently disconnect the deployment from its existing accounts. CI should reuse the public ID and reference the operator secret through the API service identity. A build runner does not need to read either payload.
