# Operating Ododo on Google Cloud

This directory uses **Python CDKTN** to synthesize OpenTofu JSON in `.out/<environment>/stacks/<environment>`. The pinned provider definitions live in `module/providers.tf`. The project name, GCS bucket, state prefix, chain and public hosts are derived from one explicit `ODODO_ENV`. Only `production` owns the apex. All environments use us-central1 in the ramate.io organization.

## Prerequisites

Use an authenticated gcloud account and ADC, Node for jsii, Python 3.12+, OpenTofu 1.11+, Cloud SQL Auth Proxy v2, crane, Rust 1.95 and the locked npm dependencies in `packaging/web/smoke`. Run from this directory unless indicated otherwise.

```sh
python3 -m venv .venv
source .venv/bin/activate
pip install -r requirements.txt
python -m unittest
ODODO_ENV=preview python synth.py
export ODODO_ENV=staging
```

Synthesis is local. Do not bootstrap preview just to test it. Project creation requires organization permissions. Confirm active billing, credits, project quotas, IAP organization membership, and that the public zone still delegates to the assigned nameservers. Check existing A, AAAA and CNAME records for the three hostnames. The shared zone is `ododo-org` in `fair-sandbox-518703-m3`.

## First installation only

1. Use `bash bootstrap.sh` once for a new environment. This creates the project, links its billing account, enables APIs, creates the versioned private GCS bucket, provisions the IAP service identity and sets a project-specific gross monthly budget. Inspect partial results after any error. Never recreate a project or bucket to retry a failed step.
2. For the build project only, run `bash build-bootstrap.sh` once to create the immutable staging repository, source bucket and build service account. Other environments have their own immutable repository managed by OpenTofu.
3. With no release file yet, run `python deploy.py plan`, inspect all additions, then `python deploy.py apply`. The initial plan creates DNS and TLS with empty backends, isolated service accounts and a protected PostgreSQL instance. It may take several minutes before Google issues the certificate.
4. From the repository root with the virtual environment active, run `deploy/keys/provision.sh "ododo-$ODODO_ENV-970923" "$ODODO_ENV"`, then `python deploy/gcp/database.py` **only on the new empty instance**. See [key handoff](../keys/README.md). The database bootstrap gives postgres an ephemeral random password, uses a private Unix socket to the authenticated proxy, installs vector and runs both migrations under the application role. The URL specifies local socket transport. The connector encrypts the connection to Cloud SQL. The role owns application tables and has schema creation rights because the server reruns migrations at startup. Run `python deploy/gcp/catalog.py` from the same trusted checkout to populate missing admin previews. It reads the application URL in memory and never replaces existing images. Inspect a partial failure before proceeding. Never put credentials in Terraform, shell history or build substitutions.

## Build and release

Build from a clean commit at repository root. Review `gcloud meta list-files-for-upload` first. Changes to the infrastructure or smoke scripts alone do not change image contents.

```sh
p=ododo-staging-970923
sha=$(git rev-parse HEAD)
gcloud builds submit . --project="$p" --region=us-central1 --config=deploy/cloudbuild.yaml \
  --service-account="projects/$p/serviceAccounts/ododo-builder@$p.iam.gserviceaccount.com" \
  --gcs-source-staging-dir="gs://$p-sources/upload" --substitutions="_REGION=us-central1,_TAG=$sha"
cd deploy/gcp
ODODO_ENV=staging python release.py "$BUILD_ID" "$sha"
export ODODO_ENV=staging
python deploy.py plan
# Review the plan and the public release manifest.
python deploy.py apply
python verify.py
```

For an independent release append the service name, e.g. `ODODO_ENV=staging python release.py "$BUILD_ID" "$sha" server`. The other two digests stay pinned. The manifest records each service's build and SHA. Use `deploy/cloudbuild.server.yaml` for API-only builds. For web configuration changes use `deploy/cloudbuild.web-config.yaml` with the additional substitution `_DIGEST` set to the previously tested web digest. For an admin-only release select `admin` from the full build. Apply only after verifying the plan changes the intended service. The wrapper checks bucket ownership, versioning, public access prevention, backend identity and default workspace. It rejects deletions. GCS locks the state during writes. Never force-unlock an active run. Restore an older state object generation only for state recovery after comparing real resources, with deployers stopped. A service rollback does not require state restoration.

## Verification and promotion

From the repository root run the following with a local Chromium binary or Playwright's installed Chromium. Use a private directory for test artifacts.

```sh
host=staging.ododo.org
if [ "$ODODO_ENV" = production ]; then host=ododo.org; fi
out=$(mktemp -d)
SMOKE_URL="https://$host" SMOKE_HOSTED=1 SMOKE_OUT="$out" node packaging/web/smoke/smoke.mjs
cargo run --locked -p apa-kan-admin --example verify_login
```

The browser test exercises the actual WASM UI and creates an ordinary two-seat game. Its guest reopens the game in a fresh tab. For an initial restart test before announcing the release, set `CHECK_RESTART=1` on the login check, then roll the API revision with an unchanged image by adding `"restart": {"server":"1","admin":"1"}` to the release manifest and running the plan and apply steps. Increment the marker for subsequent tests. Confirm session invalidation and repeat sign-in. Run `python deploy/gcp/verify.py "$out/hosted.json"` to compare the game ledger after restart. Test the IAP challenge in a signed-out browser and owner sign-in with the correct environment's signing key. Keep that key outside build and test automation.

Only after staging passes, bootstrap production if necessary, then in this directory run `export ODODO_ENV=production` and `python release.py "$sha"`. It copies the tested images by digest into the target project and verifies the registry results. Review and apply a fresh production plan. Repeat all checks against the apex. Changing an environment manifest never moves the other environment's state.

## Rollback and availability

Restore the affected service's last known good digest in its environment manifest, review a new plan and apply it. For an emergency switch, use `gcloud run services update-traffic SERVICE --region=us-central1 --project=PROJECT --to-revisions=KNOWN_GOOD_REVISION=100`, then reconcile the manifest and traffic policy before further deploys. Keep old images and revisions available. Verify HTTPS, login, ledger and game after each change. Use additive, backwards-compatible migrations first. Backfill separately and delay removal until the rollback window closes. For incompatible data changes, restore PITR to a separate instance and validate recovery before any cutover.

Each service scales to zero with one configured instance per revision. New revisions, crashes and idle shutdowns can clear sessions. Sign in again after restart. Rolling updates can briefly overlap instances. PostgreSQL is single-zone and shared-core. There is no automatic failover. Daily backups retain seven copies and transaction logs cover three days. Test restore periodically. NoopMailer does not send email recovery messages. Retain device keys and back up both administrative identities securely.

## Proposed GitHub Actions pipeline

Use GitHub OIDC and Workload Identity Federation with conditions on the immutable repository and owner IDs, approved workflow, protected ref and environment. Avoid service account key files. Run locked builds, host and admin tests, PostgreSQL integration, Python isolation tests, synthesis and validation on PRs. Forks receive no credentials. Run trusted plans using separate read-only identities and controlled state locking after review. Restrict plan artifacts and logs. Do not run contributor code with production state access.

On merge build once, save the SHA and digests, deploy staging and run smoke tests. Require owner approval in a protected production environment for promotion of the tested digests. Serialize applies per environment. Use separate identities for builds, registry promotion, service releases and infrastructure changes. Limit production backend access to production automation and recovery operators. Keep bootstrap, signing keys and broad IAM changes outside ordinary releases. Enable manual per-service promotion and rollback with the same checks.

## Costs

At 730 hours per month, two db-f1-micro instances cost about $15.33 combined, two 10 GiB SSDs about $3.40, and one global HTTPS forwarding rule per project about $36.50. Allow about $35 more for backups, traffic, external addresses, requests, logs, DNS, registries, state, build storage and builds at low usage. A 90-minute E2_HIGHCPU_8 build costs about $1.40 before credits. Recheck billing reports for actual usage. Each $120 budget excludes credits and alerts at 50%, 80%, 100% actual and 100% forecast. They do not stop resources. Watch the account total and trial expiration. Investigate excess traffic early and halt new builds or public ingress if needed. Avoid enabling paid billing without owner consent.

Pricing references include [SQL](https://cloud.google.com/sql/pricing), [load balancing](https://cloud.google.com/load-balancing/pricing), [builds](https://cloud.google.com/build/pricing), [Cloud Run](https://cloud.google.com/run/pricing) and [budget behavior](https://docs.cloud.google.com/billing/docs/how-to/budgets).
