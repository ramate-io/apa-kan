# Ododo deployment, 24 December 2026

At the initial handoff the staging and production services used the same three verified image digests in separate us-central1 repositories. See [operations and rollback](README.md) for the build, recovery, budget and current GitHub Actions workflow.

| Environment | Project | Game | API | IAP |
| --- | --- | --- | --- | --- |
| Production | [ododo-production-970923](https://console.cloud.google.com/run?project=ododo-production-970923) | [ododo.org](https://ododo.org) | [Health](https://api.ododo.org/health) | [Admin](https://admin.ododo.org) |
| Staging | [ododo-staging-970923](https://console.cloud.google.com/run?project=ododo-staging-970923) | [staging.ododo.org](https://staging.ododo.org) | [Health](https://api.staging.ododo.org/health) | [Admin](https://admin.staging.ododo.org) |

## Owner access

Use `liam@ramate.io` for Google sign-in. Use version 1 from the corresponding Secret Manager page only in that environment's HTTPS admin form. Clear the clipboard afterward. See [key management](../keys/README.md). Do not paste the key into a ticket, chat, build or game.

| Environment | Admin public ID | Owner-only secret |
| --- | --- | --- |
| Production | `6798797872eb7a411b25117605f151649dd1e0ff2c59d5ffbcf3d62a10ebfb56` | [Secret Manager](https://console.cloud.google.com/security/secret-manager/secret/ododo-production-admin-seed/versions?project=ododo-production-970923) |
| Staging | `bea86aeb16c4e7bbabe277c1c62f3c0bb5d3f53032fbb25f4b7aaf4ef91d6b2f` | [Secret Manager](https://console.cloud.google.com/security/secret-manager/secret/ododo-staging-admin-seed/versions?project=ododo-staging-970923) |

## Delivery rehearsal

Staging now serves the [5ff0c0e build](https://console.cloud.google.com/cloud-build/builds;region=us-central1/7b07a199-4010-4bbe-a78f-3fc8f4f6225d?project=ododo-staging-970923). Its release history ID is `01798143853803913000-2`. Production remains on the initial release below. Use the [runbook](README.md#delivery) for current digests and rollback.

The operator ran the delivery script against staging. The pre job applied both existing baselines and the new game audit table. The initial candidate gate stopped before routing traffic because Cloud Run retired an untagged idle revision. After adding a temporary zero-traffic tag and checking container health, the same build passed a second pre job, public checks, browser gameplay, reconnect and ordinary player login with admin access denied. The [post job](https://console.cloud.google.com/run/jobs/executions/details/us-central1/ododo-migrate-rrlqx/tasks?project=ododo-staging-970923) verified three game streams. Both infrastructure plans converged after accounting for revision names assigned by Cloud Run.

The GitHub environments and federation are provisioned. The main-only credential exchange and approved production promotion still need their first main-branch run. No GitHub release was published during this rehearsal.

## Initial release evidence

See [production manifest](releases/production.json) and [staging manifest](releases/staging.json) for full commit and build IDs, digest pins and restart markers. The web image applies the gzip fix to the original WASM build. The server includes the PostgreSQL rating decoder fix. Avoid rolling back to the original server or uncompressed web configuration.

| Service | Cloud Build | SHA-256 digest |
| --- | --- | --- |
| Web | [7de3b6c](https://console.cloud.google.com/cloud-build/builds;region=us-central1/b0254f7b-dde8-4ff5-becd-76df374688e0?project=ododo-staging-970923) | `4c0edc9e13b9dcc63d594fcce1c48baa85571dfd7c2e75f1c0b37e114a80fe99` |
| API | [7f3ff2d](https://console.cloud.google.com/cloud-build/builds;region=us-central1/92cd48fd-cfea-4436-879e-b3822cecc538?project=ododo-staging-970923) | `ccda798e0ce88cb700a5bce7779f19c4ca8832124e122635c5ffa37bf9e871ee` |
| Admin | [776f3ee](https://console.cloud.google.com/cloud-build/builds;region=us-central1/494ae274-ea6e-43ef-a8ff-6cc066e8e371?project=ododo-staging-970923) | `361d1251b7a359e35da8cb4044c0e53c8005c19f0f87394749f12789425e37b7` |

Both deployments passed external HTTPS and health checks, allowed and disallowed CORS origins, gzip delivery, mobile and desktop WASM play, puzzles, hosted two-player moves, fresh-tab reconnect, signed player login, denial of admin privileges to players, IAP enforcement, blocked direct admin URLs and PostgreSQL persistence after restart. The API and panel use in-memory sessions. Reauthenticate after restarts. Smoke tests created disposable player accounts and matches. The database and ledger share PostgreSQL 16 with pgvector 0.8.7. Both stacks produced zero-change OpenTofu plans after verification. A third stack named preview was synthesized and validated only.

## Budget and continuity

The initial billing overview showed $300 in trial credits, 90 days remaining and $0 of December spend posted. No paid upgrade was made. Trial exhaustion or expiry can stop service. Check the [billing overview](https://console.cloud.google.com/billing/01DABB-9FD76A-6CB69C) for updated usage. The five builds used roughly 19 minutes of build compute, about $0.30 before discounts at [listed rates](https://cloud.google.com/build/pricing). At low traffic, allow approximately $90 for a full month across both deployments, or roughly $25 for December 24–31. Existing services and heavy traffic can change this estimate. The separate $120 gross alerts leave $60 of the requested $300 budget unallocated. They do not enforce a hard cap. No email recovery service is configured.
