# P04 — Network, security and operations contracts

**Status** — Documentation implemented. Network, database, security,
performance and deployment behavior still need implementation evidence.

## Entry and output

P03 committed the nine fundamental contracts on
`phase/origins-foundation` at `230839340e706649b17d55db182a4af913a2373c`.
P04 completes C006–C010 and C023–C025 with the P03 template and stable IDs.
The [index](../contracts/INDEX.md) keeps the remaining 11 gameplay and
persistence-related documents planned for P05. C025 carries its already
evidenced Classic boundary into the combined delivery contract.

- Full AOI views use incremental spatial indexing, explicit epochs and
  admission limits, with visibility of every relevant threat preserved.
  The wire uses a bounded binary WebSocket envelope and Postcard DTOs.
- The client renders independently of the simulation, interpolates remote
  entities and reconciles local movement against authoritative snapshots.
  The server distinguishes replaceable unsent snapshots from reliable
  messages and closes stalled connections under the bounded queue policy.
- Local development credentials are explicit and loopback-only. The server
  fences session replacement and late callbacks. Operator endpoints are
  private and Origins releases and databases remain separate from Classic.
- [Security](../SECURITY.md), [performance budgets](../PERFORMANCE-BUDGET.md)
  and [operations](../OPERATIONS.md) connect implementation decisions to
  observable evidence. [ADR-0007](../decisions/ADR-0007-region-aoi.md) and
  [ADR-0008](../decisions/ADR-0008-direct-binary-websocket.md) record the
  rejected scope expansion and the chosen wire and replication paths.

## Validation and next gate

Reviewed Markdown structure, relative links, catalog status and
cross-contract terminology, and ran `git diff --check`. The
[design review evidence](../evidence/P04-NETWORK-REVIEW.md) records the
observed checks. No infrastructure was provisioned for this design phase.
Build, browser, session, network, PostgreSQL and load evidence remain with
their implementation gates.

The proposed capacities, timeouts and byte/RSS budgets are initial
engineering targets. The owner still needs representative measurements
before treating them as supported limits. C015–C018 must define durable
session storage, checkpoint and handoff semantics and recovery before
dependent runtime work. P12 owns the authorized short local measurement.
P05 may proceed on the owner's next phase instruction.
