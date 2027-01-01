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

Synthesis is local. Do not bootstrap preview just to test it. Project creation requires organization permissions. Confirm active billing, credits, project quotas, and that the public zone still delegates to the assigned nameservers. Check existing A, AAAA and CNAME records for the three hostnames. The shared zone is `ododo-org` in `fair-sandbox-518703-m3`.

## First installation only

1. Use `bash bootstrap.sh` once for a new environment. This creates the project, links its billing account, enables APIs, creates the versioned private GCS bucket, sets a project-specific gross monthly budget. Inspect partial results after any error. Never recreate a project or bucket to retry a failed step.
2. For the build project only, run `bash build-bootstrap.sh` once to create the immutable staging repository, source bucket and build service account. Other environments have their own immutable repository managed by OpenTofu.
3. With no release file yet, run `python deploy.py plan`, inspect all additions, then `python deploy.py apply`. The initial plan creates DNS and TLS with empty backends, isolated service accounts and a protected PostgreSQL instance. It may take several minutes before Google issues the certificate.
4. From the repository root with the virtual environment active, run `deploy/keys/provision.sh "ododo-$ODODO_ENV-970923" "$ODODO_ENV"`, then `python deploy/gcp/database.py` **only on the new empty instance**. See [key handoff](../keys/README.md). The database bootstrap gives postgres an ephemeral random password, uses a private Unix socket to the authenticated proxy, installs vector and runs the pre migration binary under the application role. The URL specifies local socket transport. The connector encrypts the connection to Cloud SQL. The role owns application tables and has schema creation rights for the migration job. Run `python deploy/gcp/catalog.py` from the same trusted checkout to populate missing admin previews. It reads the application URL in memory and never replaces existing images. Inspect a partial failure before proceeding. Never put credentials in Terraform, shell history or build substitutions.

5. After the new API is serving, complete the [first owner registration](../keys/README.md#first-registration-on-a-new-ledger) once. Skip this for an existing ledger.

## Delivery

The [Ododo delivery workflow](../../.github/workflows/ododo.yml) is the application entrypoint. Its [release signal](../../.github/workflows/ododo-release.yml) has no privileges. The workflow on main consumes the completed release event and reads the tested manifest for the exact commit. [Checks](../../.github/workflows/ododo-checks.yml) run without cloud credentials, including PostgreSQL 16 with pgvector, signed replay, isolated synthesis, provider validation and mocked OpenTofu plans. Only an authenticated operator can see an actual state-backed infrastructure plan.

| Event | Result |
| --- | --- |
| Merge to main | Run checks. Automatic staging builds and deploys rules v1 while the accounts transition is pending. |
| Publish a release at a fully verified staging commit | Wait for production environment approval. Copy those exact digests, then verify production. |
| Run workflow on main with `stage` | Build or reuse the checked-out main SHA. Leave the target blank for main or give a cached build SHA to retry. Only a complete staging run can authorize promotion. |
| Run `promote` in production | Supply the 40-character staging SHA. Select all or a single service. |
| Run `rollback` | Supply the environment's earlier history ID and select all or one service. No database downgrade runs. |
| Run `audit` | Supply the live server source SHA and select all. Replay every signed game into the disposable audit projection. |
| Run `contract` | Supply the live server SHA and select all. Available only after adding a versioned contract. Complete it in staging first. |

The [account cutover](../../packaging/web/ACCOUNTS.md#cutover-decision) is part of the transition to rules v3, which includes the v2 account changes and Developed play. During cutover, main pushes with new rules run checks and skip deployment before cloud authentication or image builds. The checks summary records the hold. Manual jobs still enforce the live compatibility check in `rollout.py`. Update automatic eligibility in the checks workflow with the reviewed transition. A workflow edit alone cannot permit a new rules version.

For a maintenance release while main is held, commit one reviewed full application SHA to [maintenance-revision](maintenance-revision) on main. This pin authorizes that exact revision's application and delivery scripts. Dispatch `stage` on main with that SHA and service `all`. Validation and deployment both check out the pinned commit, while workflow permissions and approvals still come from main. A tag or arbitrary dispatch input cannot select new executable code. Remove the pin when the release line retires. Existing verified manifests remain usable under the compatibility rules.

Allow staging to finish before publishing. The production approval applies to manual operations too. The owner can approve their own release. The workflow accepts only main and serializes deployments per environment. Each environment has a dedicated OIDC pool and service account bound to the numeric repository and owner IDs, workflow file, ref, event and environment. Actions has no state access, IAM editing or direct Secret Manager reads. A deployer controls the code running under the runtime identities and must be treated as trusted with the data those identities can reach. The migration identity uses the existing application database role and has no signing keys.

[rollout.py](rollout.py) tags each zero-traffic candidate to activate its startup probe, requires both Ready and ContainerHealthy for the expected digest, removes the temporary tag at cutover and moves traffic one service at a time, API first. The API probes HTTP health. Default Cloud Run URLs remain disabled, so public HTTPS, hosted play, reconnect, CORS, login, anonymous admin denial and ledger checks run after cutover. For compatible upgrades, a caught failure restores the prior revisions in reverse order. Readiness does not guarantee a successful public smoke test. A failed cutover may be briefly visible.

Release history is append-only for the deployer. The initial record is `00000000000000000000-0`. Inspect history in the release bucket. Use the filename stem as a rollback target. For mixed releases check individual `sources` entries. Verify the running service against the latest successful record.

```sh
export ODODO_ENV=staging
gcloud storage ls "gs://ododo-$ODODO_ENV-970923-releases/history/"
python verify.py
```

For a first signed Access activation, follow [Access recovery](#signed-access-migration) below. Never restore a legacy server or panel after the new API has taken traffic.

For other interruptions, inspect traffic and the last release record before retrying. A force-cancel, runner loss or infrastructure outage can interrupt restoration. Restore each affected service to its recorded serving revision with `gcloud run services update-traffic SERVICE --project=PROJECT --region=us-central1 --to-revisions=REVISION=100`, then verify. Keep previous images available. A service rollback never requires restoring OpenTofu state. Existing builds are recorded under `builds/` and complete staging passes under `verified/`. The Git manifests in `releases/` seed the initial infrastructure only. Use `release.py` only to prepare a first installation.

## Hosted play from v0.2.0

The current [manifest](compatibility.json) declares rules 6, game projection 7 and bench draft reader 3. New signed matches start with `game.create_owned_v2`. Previous signed streams retain v1 Control or v3–5 Developed C. Direct previews stay opt-in.

Use the explicit Developed cutover for **all services** from the random-packs release. Drain old ranked tickets before switching writers, check signed replay on a disposable database copy, and verify the server and client together on staging before promotion. Test a saved eleven, both signed seats and an older match in progress. Keep the v7 reader on rollback once a new create has been accepted. Use a compatible build that understands both create versions and preserves the rules of existing matches.

Within the same rules version, a bench reader upgrade checks the new server with the old client and records that combination before switching web and admin. The hosted smoke checks the older lobby at that checkpoint and both signed draft rounds on the new client. Keep the upgraded reader when rolling back the web client. An earlier server cannot replay the new signed games.

## Signed Access migration

[Access](../README.md#access-in-ododo-admin) changes how permissions are read and written. It does not require a table rewrite. The first verified login imports an eligible administrator by appending a signed grant. Existing revocations and expiry continue to apply after restart. An active linked or recovered key can exercise the account's grants. The admin login is public through the HTTPS load balancer. Only an active signed account with elevated access receives an admin session. The direct Cloud Run URL stays disabled.

### Local rehearsal

From the repository root, activate the deployment Python environment and install the locked dependencies in `packaging/web/smoke`. Use Chromium installed by Playwright or set `CHROMIUM_PATH`. Put `initdb`, `pg_ctl` and `psql` from a PostgreSQL installation with pgvector on PATH. The v0.2.0 Git object must exist locally.

```sh
SMOKE_OUT="$PWD/smoke-out/access" deploy/gcp/rehearse-access.sh
```

The script builds the pinned release and the checkout. It uses a temporary PostgreSQL cluster over a private Unix socket and generates temporary identities. Chromium signs in on the old app, upgrades, grants and delegates permissions, revokes the parent, and signs in again after restarting both services. An independent Auditor grant must survive. The test also rejects an unknown legacy administrator, a damaged ledger head and a different operator. The script leaves local screenshots and makes no deployment requests.

### Activation and recovery

The first `admin_access` transition requires a full release with matching game rules, projection, API, transaction domain and bench format. Once Access is active, use the explicit Developed transition to reach projection 5 from either Access v1 or projection 4. See [Shop operations](SHOP.md).

1. Confirm a recoverable database backup and preservation of the chain and operator identity. Review all legacy administrators and keys. Keep first-login bootstrap off. Pause permission changes until verification completes.
2. The existing migration job receives only public account and operator IDs for `access-check`. It replays the pinned account and roles in a read-only snapshot. Unexpected elevated users, non-genesis active keys on the pinned account, pending recovery or mismatched history stop the first activation. Investigate a refusal without deleting grants or ledger rows.
3. The workflow prepares zero-traffic revisions, records the original and intended image digests under `access/<sha>.json`, then routes API, admin and web in order. These are separate traffic changes. Sign in again after cutover. Check the owner in People, History and a normal player's denial of admin access.
4. If interrupted, retry the identical SHA and full selection. The workflow checks the operator and digests, skips services already at the target and repeats verification before recording success. Once the API can accept signed grants, the workflow never automatically returns it to a legacy reader. If a different image is serving or there are new unreviewed grants, stop and reconcile before attempting a forward repair. No downgrade to the old privilege model is supported.

## Large changes

1. Add a uniquely named SQL file under `apa-kan/server/migrations` and append an entry to the appropriate list in [migrations.rs](../../apa-kan/server/src/migrations.rs). Never edit a recorded SQL body, including the original platform and ledger baselines. Keep each step transactional. The runner uses a session advisory lock, a five-second lock timeout, a two-minute SQL timeout and one transaction per schema step. The job has one task, no automatic retries and a 30-minute timeout.
2. Expand with nullable columns, new tables or other changes tolerated by the old service. The pre job runs before any traffic changes. Managed APIs check history on startup. The local development initializers remain available. Keep new writes readable by the prior server throughout the rollback window.
3. Use post steps for compatible changes after verification. For large backfills implement bounded units with a durable progress marker, following the per-game audit in the runner. It replays changed streams from a consistent snapshot, validates the chain, stream, sequence and head, and commits a versioned game view per stream. A retry skips matching heads. The projection is a point-in-time audit, never a source of signed transactions. A stream may advance again during a run.
4. Update [compatibility.json](compatibility.json) and health metadata together. A fixed signed game guards v1 replay. Changes to the transaction domain, rules or API fail closed until a transition supporting both generations is implemented. Use separate adapters and historical fixtures before extending that gate. A declaration alone cannot implement a new protocol.
5. Switch readers in a later release. Test restore to a separate instance, retire incompatible clients and wait out the rollback window. Append destructive SQL to CONTRACT only in a subsequent release. Increment the declared epoch to match the contract count. Run the manual operation on staging and confirm the result before approving production. Recording the epoch before execution prevents unsafe rollback even if the job is interrupted. Retry the same operation after diagnosis. No destructive steps ship in epoch zero.

## Browser signing cutover

Deploy the browser signer through delivery first, leaving IAP in place during that deployment. The release archive records the signer format. The stack apply checks the current admin digest against the archive before removing IAP, and delivery refuses a rollback to the old key-collecting service. Apply the isolated staging plan and run `ODODO_SIGNER_ONLY=1 python verify.py` with ODODO_ENV set. Confirm signed login, anonymous rejection and denial for an ordinary account before promotion. Repeat for production after the promoted revision is serving. The old IAP-specific IAM grants are retired and the API is left enabled without an IAM binding to this app.

## Infrastructure changes

Use the [Python CDKTN root](synth.py) and [delivery resources](delivery.py). The staging root also owns both GitHub environment protections. Authenticate the provider via a scoped GitHub token in the environment. The deployment identities cannot apply this stack.

```sh
export ODODO_ENV=staging
export GITHUB_TOKEN="$(gh auth token)"
python deploy.py plan
# Review the saved plan before applying.
python deploy.py apply
unset GITHUB_TOKEN
```

Use a fresh plan for production. The wrapper checks organization, bucket ownership, versioning, public access prevention, backend identity and workspace. It rejects deletions and binds apply to the saved plan. OpenTofu owns service settings, identities, job configuration and access. It ignores image and traffic changes managed by delivery. If a service template changes, the wrapper generates a final plan with a fresh Cloud Run revision name only for the affected service. Review the final plan after the replanning notice. Confirm the serving digest and traffic before deploying a candidate. Coordinate infrastructure changes with releases and never force-unlock an active deployment. Apply an infrastructure expansion before merging dependent application changes.

## Availability


Each service scales to zero with one configured instance per revision. New revisions, crashes and idle shutdowns can clear sessions. Sign in again after restart. Rolling updates can briefly overlap instances. PostgreSQL is single-zone and shared-core. There is no automatic failover. Daily backups retain seven copies and transaction logs cover three days. Test restore periodically. Hosted email uses the private PostgreSQL mail adapter and per-environment Resend credentials. Retain device keys and back up both administrative identities securely.

## Costs

At 730 hours per month, two db-f1-micro instances cost about $15.33 combined, two 10 GiB SSDs about $3.40, and one global HTTPS forwarding rule per project about $36.50. Allow about $35 more for backups, traffic, external addresses, requests, logs, DNS, registries, state, build storage and builds at low usage. A 90-minute E2_HIGHCPU_8 build costs about $1.40 before credits. Recheck billing reports for actual usage. Each $120 budget excludes credits and alerts at 50%, 80%, 100% actual and 100% forecast. They do not stop resources. Watch the account total and trial expiration. Investigate excess traffic early and halt new builds or public ingress if needed. Avoid enabling paid billing without owner consent.

Pricing references include [SQL](https://cloud.google.com/sql/pricing), [load balancing](https://cloud.google.com/load-balancing/pricing), [builds](https://cloud.google.com/build/pricing), [Cloud Run](https://cloud.google.com/run/pricing) and [budget behavior](https://docs.cloud.google.com/billing/docs/how-to/budgets).

See [Shop operations and Developed cutover](SHOP.md) for the reviewed transition, Stripe setup and payment recovery.

## Rated play

Migration 006 adds queue and result storage. The first server that accepts timed games declares `ranked=1`. Follow the [Developed cutover](SHOP.md#developed-migration) for this upgrade, including when staging already has owned decks. Use all services and a reviewed main SHA. Save a fresh backup, check the account projections and replay signed games before traffic moves. The server goes first. A previous server cannot enforce reservations, timeouts or rating settlement, so recover forward with the ranked reader.

If production is still awaiting the transition and the candidate changes, repeat the full staging review with `cutover=developed` on the new commit. A normal staging record cannot be promoted across the transition or overwritten by a later review. See [rated play](../../docs/ranked-play.md) for clock and restart semantics.
