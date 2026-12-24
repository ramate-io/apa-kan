#!/usr/bin/env bash
# Bootstrap exactly one application admin and one stable ledger operator per environment.
# Only a public admin account ID goes to stdout. Never run via an untrusted CI checkout.
set +x
set +a
set -euo pipefail
umask 077
ulimit -c 0

fail() { printf '%s\n' "$*" >&2; exit 1; }
[[ $# == 2 ]] || fail "Usage: deploy/keys/provision.sh PROJECT_ID ENVIRONMENT"
project=$1
environment=$2
[[ $project =~ ^[a-z][a-z0-9-]{4,28}[a-z0-9]$ ]] || fail "Invalid Google Cloud project ID"
[[ $environment =~ ^[a-z]([a-z0-9-]{0,61}[a-z0-9])?$ ]] || fail "Invalid environment"
cd "$(dirname "$0")/../.."

# Prevent gcloud HTTP tracing from recording request bodies, even if enabled locally.
export CLOUDSDK_CORE_DISABLE_FILE_LOGGING=true
cloud=(gcloud secrets --project="$project" --quiet --no-log-http --verbosity=error)
for role in admin operator; do
    name="ododo-$environment-$role-seed"
    if ! "${cloud[@]}" describe "$name" --format='value(name)' >/dev/null 2>&1; then
        # create fails if a secret already exists, including a concurrent bootstrap.
        # Never automatically add another version or replace a disabled identity.
        unset seed
        seed=$(openssl rand -hex 32)
        [[ $seed =~ ^[0-9a-f]{64}$ ]] || fail "Could not generate a 32-byte seed"
        opts=(--replication-policy=automatic --data-file=-)
        if [[ $role == admin ]]; then
            id=$(printf %s "$seed" | cargo run --quiet --locked -p apa-kan-tx --example admin_account)
            [[ $id =~ ^[0-9a-f]{64}$ ]] || fail "Invalid public admin account ID"
            opts+=("--set-annotations=admin_account=$id")
        fi
        printf %s "$seed" | "${cloud[@]}" create "$name" "${opts[@]}" >/dev/null 2>&1 ||
            fail "Failed to create $name in $project. Check IAM, enabled APIs and any concurrent provisioning."
        unset seed
    fi
    state=$("${cloud[@]}" versions describe 1 --secret="$name" --format='value(state)')
    [[ $state == ENABLED ]] || fail "$name version 1 is unavailable. Restore the identity before deploying."
done

# The public annotation lets future runs work without secretAccessor privileges.
account=$("${cloud[@]}" describe "ododo-$environment-admin-seed" --format='value(annotations.admin_account)')
[[ $account =~ ^[0-9a-f]{64}$ ]] || fail "Missing public admin account annotation. Verify the existing identity."
printf '%s\n' "$account"
