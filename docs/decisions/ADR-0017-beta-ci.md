# ADR-0017 — Fast hosted CI during beta

**Status** — Accepted by owner instruction on 2026-11-30; amended by owner Decision 10 (BE25) on 2026-12-01.

## Decision

Keep the protected branch's `ci / check` status. Until Origins leaves
beta and enters release, run three hosted lanes.

- `quality` checks formatting, gameplay and asset registries, and
  workspace manifests.
- `core` runs the named P06 core, content and wire smoke contracts.
- `server` checks the authoritative server, admin CLI (`tbg-backend-admin`),
  and headless load client binaries, and runs the in-memory `tbg-world-backend`
  unit and integration suites (`account_security`, `economy_fixes`,
  `security_fixes`, `distributed_fixes`, `integrity_and_concurrency`,
  `protocol_v2`). PostgreSQL-backed backend and server suites stay local via
  `scripts/origins-db-fixture.sh` so CI stays fast and strictly at three lanes.

The required aggregator fails if a lane is missing, skipped, cancelled
or unsuccessful. Classic's archived automation stays under
[ADR-0014](ADR-0014-origins-only-ci.md).

## Consequences

Phase reports continue to require the focused evidence defined in their
specifications, including disposable PostgreSQL and client checks when
the phase changes those paths. The test sources and local fixtures
remain available. Heavy hosted verification, full client builds,
packaging, load and other release checks require the owner to confirm
that the game has left beta and entered release. This decision creates
no publication workflow.
