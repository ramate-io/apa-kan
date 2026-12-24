# Ododo delivery issue drafts

## 1. Test changes and publish immutable staging builds

Today release builds require a workstation and a hand-edited manifest. Run unprivileged pull request checks, then build on main and record a verified staging release keyed by commit.

Acceptance criteria

- Test the Rust migration runner against an isolated pgvector database and validate synthesized infrastructure without cloud credentials.
- Serialize staging deployments and carry all three Cloud Build image digests through verification.
- A failed smoke test must never produce a promotable release.

## 2. Promote verified releases with environment-specific identities

Give Actions short-lived, repository-bound credentials. Keep state, IAM edits and secret reads outside the deployer's permissions.

Acceptance criteria

- Only trusted main builds can deploy staging. Production requires approval and an exact tested release.
- Copy by digest, hold candidates off traffic until ready and verify external behavior after cutover.
- Support deliberate per-service promotion and rollback. Preserve the last known good manifest separately for each environment. Restore traffic after a failed cutover.

## 3. Move schema changes out of API startup

The two PostgreSQL initializers currently execute on every cold start. Provide a dedicated migration job and a safe upgrade from the existing schema.

Acceptance criteria

- Serialize transactional changes, reject checksum drift, and verify repeat runs, failures and legacy data preservation.
- Execute additive migrations before rollout and resumable backfills after smoke tests. Use a separate approved operation for breaking changes.
- Keep local development and existing deployments working. Prevent rollback across an incompatible schema boundary.

## 4. Preserve signed history and client compatibility across upgrades

Make the supported API, transaction, replay and projection formats explicit.

Acceptance criteria

- Check compatibility before promotion and exercise replay of historic signed data in tests.
- Provide a repeatable projection rebuild and comparison against authoritative history. Never rewrite signed events during a migration.
- Document how to stage, verify, contract and recover a large change.
