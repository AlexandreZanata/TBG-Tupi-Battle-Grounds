# C025 — Delivery and operations

**ID** — `C025`

**Version** — 0.2.0

**Status** — Partially implemented. P02 covers Classic delivery safeguards. P07 covers local Origins startup and drain. Origins beta CI preserves the required three-lane gate. Release and backup gates remain pending.

**Owner** — Project owner, release maintainers and operators.

**Consumers** — Origins and Classic CI maintainers, operators, reviewers and support.

## Scope

Preserve Classic delivery rules and define a separate Origins build,
configuration, deployment and shutdown boundary. The Technical Preview
plans controlled downtime on a single authoritative server. Public service
activation, HA, physical distribution and rolling upgrades are future work.

## Inputs and outputs

Inputs include reviewed source and package manifests, dependency locks,
protocol/content/schema versions, health and admission state, pending
durable operations and operational credentials from a protected source.
Outputs include a scoped CI result, independently attributable artifact,
verified configuration, drain status and a reviewable production decision
or recovery record.

## Invariants

| Stable ID | Requirement |
| --- | --- |
| `C025-I01` | Compare Classic against the last relevant published candidate using the Classic tree at each source SHA. A byte-identical relocation or Origins-only change cannot request Classic publication. Substantive Classic and relevant shared inputs remain visible. |
| `C025-I02` | Execution-branch pushes, PRs and tag pushes cannot promote Classic. Automatic publishing retains the reviewed-main, repository and source identity gates. Manual promotion remains tied to exact-source reviewed artifacts. |
| `C025-I03` | Classic production-capable workflow definitions require the explicit `TBG_CLASSIC_RELEASE_ENABLED=true` gate plus existing release requirements. Missing or incomparable baselines and invalid provenance cannot authorize a release. |
| `C025-I04` | Retain Classic workflow identities, package and receipt names, contract/schema gates, attestations and host acceptance. Origins artifacts are ineligible for Classic production. |
| `C025-I05` | Preserve the fail-closed Classic `check` and existing required lanes. Add Origins CI only for real, independently scoped packages and fixtures. |
| `C025-I06` | Any Origins build or release binds a reviewed SHA to its lockfile, target, artifact digest, and applicable wire/catalog/schema compatibility. Runtime configuration, artifacts, databases and endpoints belong to Origins. |
| `C025-I07` | Shut down by blocking new admissions and work needing fresh ownership, draining authoritative work, settling or explicitly failing pending durable operations, and recording the shutdown outcome before exit. Durable acknowledgments follow commit. |
| `C025-I08` | A code rollback retains newer confirmed player data. It requires a compatible schema or a controlled forward fix. Restore backups only as an explicit recovery with isolated validation and an owner-approved cutover. |

## Limits and open decisions

P12 checks the server and load client in the fast beta gate under ADR-0017. Public rollout
requires owner approval and [C023](C023-security-and-administration.md)
security gates. Shutdown deadlines, backup cadence, retention, durability
windows and recovery objectives depend on C015/C018 and operational
testing. Public service levels remain undecided.

## States and errors

Operations progress through unready → ready → draining → stopped or
degraded. Startup becomes ready only after required configuration and
durable dependencies are compatible. Draining stops admissions, new transfers and new mutating intentions at
a declared cutoff. It resolves or safely fails already accepted work, requests
checkpoints and finishes or records pending transactions before shutdown.
A timeout or database failure produces a recoverable degraded outcome
with unconfirmed work identified. Never report a clean drain or guaranteed
recovery without corresponding evidence.

## Concurrency and security

The region owner continues processing its ordered, already accepted work
as necessary during drain. Persistence workers confirm committed effects
outside the simulation tick and propagate results with operation identity.
Operators and players use distinct exposure and credentials. Keep
readiness and control interfaces private or minimally observable as
appropriate. Production configuration changes require owner authority.

## Persistence and compatibility

Persist and verify effective schema, compatibility metadata and the
checkpoint or transaction status required by C015–C018. Keep release
identities and migration paths separate from Classic. Before rollback,
establish which application builds support the live schema and saved
content references. Backups and restore tests use isolated environments,
with retention, access and verification recorded.

## Acceptance and evidence

P07 exercised local Origins startup, bounded drain and restart against
isolated PostgreSQL. The local evidence covers confirmed location state. [P07 server evidence](../evidence/P07-AUTHORITATIVE-SERVER.md).

[P02 evidence](../evidence/P02-CLASSIC-ISOLATION.md) covers Classic paths,
local scope and release interlocks. Origins acceptance still includes
wrong-schema startup, isolated backup restoration and independent CI
artifact identity. Additional checks are documented in
[Operations](../OPERATIONS.md) and [release risks](../migration/RELEASE-RISK.md).

## Planned implementation and evolution

P07–P10 prove durable startup, transaction, transfer and recovery behavior.
P12 introduces scoped validation and measurement. P13 consolidates the
Technical Preview's evidence. High availability and automatic rollback
require separate contracts and operational proof.
