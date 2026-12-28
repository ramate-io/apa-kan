#!/usr/bin/env bash
# Initial installation only. Recovery in the panel never creates an account.
set +x
set +a
set -euo pipefail
umask 077
ulimit -c 0
cd "$(dirname "$0")/../.."
case "${1:-}" in
    staging) api=https://api.staging.ododo.org ;;
    production) api=https://api.ododo.org ;;
    *) echo 'Choose staging or production.' >&2; exit 2 ;;
esac
env_name=$1
project="ododo-$env_name-970923"
pin=$(python3 -c 'import json,sys; print(json.load(open(sys.argv[1]))["admin_account"])' "deploy/gcp/releases/$env_name.json")
[[ $pin =~ ^[a-f0-9]{64}$ ]] || exit 1
status=$(curl -q -sS -o /dev/null -w '%{http_code}' "$api/v1/accounts/$pin")
case "$status" in
    200) echo 'Owner account already registered.'; exit 0 ;;
    404) ;;
    *) echo 'Unable to verify the owner account.' >&2; exit 1 ;;
esac
cargo build --locked -p apa-kan-tx --example admin_account
export CLOUDSDK_CORE_DISABLE_FILE_LOGGING=true
gcloud secrets versions access 1 --secret="ododo-$env_name-admin-seed" \
    --project="$project" --quiet --no-log-http --verbosity=error --format='get(payload.data)' |
    python3 -c 'import base64,sys; sys.stdout.buffer.write(base64.urlsafe_b64decode(sys.stdin.buffer.read().strip()))' |
    "${CARGO_TARGET_DIR:-target}/debug/examples/admin_account" --register-owner "$pin" "$env_name" |
    curl -q --fail --silent --show-error -o /dev/null --header 'Content-Type: application/json' \
        --data-binary @- "$api/v1/tx"
echo 'Initial owner registration submitted.'
