# ADR-0016 — PostgreSQL 19 for Origins

**Status** — Accepted by owner instruction on 2026-11-30.

## Context

[ADR-0005](ADR-0005-origins-stack.md) selected PostgreSQL 18.7 as a mature
series, and P07 verified its server against that image. PostgreSQL 19.0
was released on 2026-11-19 and is the current stable major, supported until
November 2031. The owner asked for the newest stable version. No Origins
database holds production data, so no data migration is involved.

## Decision

Pin the local and test database to the official image
`postgres:19.0@sha256:4ea94de574c17f0372722806c949757050fbb1cd7648410fe45d6bba275cc00e`.
The server's startup check requires major version 19 and refuses any
other. Migrations, roles and the loopback-only fixture are unchanged.

## Consequences

- Every phase from P07 on re-runs its real database tests against 19.0.
  The P07 evidence for 18.7 stays valid for the code and image it names.
- 19.0 is the first release of its series. Follow its minor releases
  through the delivery policy and re-run the database fixtures on each
  bump of the pinned digest.
- A development volume created by the 18 image keeps its old cluster in a
  version-specific directory. The 19 image starts a new, empty cluster
  beside it, so local development data is recreated by the migration and
  the credential issuer. Remove the old volume when it is no longer
  needed.
- No performance claim follows from this change. Any gain must be
  measured in P12.
