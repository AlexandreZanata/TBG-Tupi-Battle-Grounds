# C018 — World recovery

**ID** — `C018`

**Version** — 0.1.0

**Status** — Partially implemented. P07 delivers basic checkpoint recovery and local drain. Complex recovery and backup restoration remain pending.

**Owner** — Origins world, persistence and operations maintainers.

**Consumers** — Startup and admission, region owners, sessions, persistence, economy, transfers, and operators.

## Scope

Start, drain and restart one Origins world process against its own
PostgreSQL state. Define which facts survive, how to validate recovery,
and how to handle degraded storage. The preview permits a maintenance
interruption. Automatic failover, zero-downtime upgrades and distributed
ownership are future work.

## Inputs and outputs

Inputs include verified process ownership, the pinned catalog and applied
schema, current location and durable revisions, credential records, and
the transfer and reward receipts from [C015](C015-persistence-and-migrations.md).
For operator recovery, inputs also include a verified backup artifact
and its recovery point. Outputs include readiness and admission decisions,
rehydrated characters and region routes, a clean or degraded shutdown
result, and evidence describing confirmed state and possible loss.
The server measures operation and checkpoint age without placing a
wall-clock dependency in the simulation.

## Invariants

| Stable ID | Requirement |
| --- | --- |
| `C018-I01` | Admit players only after validating the chosen Origins database, applied schema, content compatibility, prior-writer quiescence and authoritative region setup. Missing or conflicting state fails closed. |
| `C018-I02` | Rehydrate character, current placement, progress and eligible credential binding from confirmed durable facts. Committed transfers and rewards remain recoverable even when the corresponding network reply was lost. Historic receipts do not overwrite later committed state. |
| `C018-I03` | Rebuild process-local entities, routes, sessions, views and simulation state through their owning contracts. Do not replay stale intentions, leases, reservations, pending messages or an unrecorded encounter from a prior process. |
| `C018-I04` | A completed movement checkpoint identifies a durable sample of position and its revision. Applying an intention, enqueueing a checkpoint or sending a view supplies no durable confirmation. Record age and failures independently of the simulation tick. |
| `C018-I05` | Storage failure freezes unresolved location or economy outcomes and blocks new work requiring unavailable durable authority. Never substitute a volatile balance or reassign ownership from an uncertain transfer. |
| `C018-I06` | Drain with an admission and mutation cutoff. Process accepted work and request final eligible checkpoints. Declare a clean drain only when required commits or definitive aborts are established and writer shutdown is confirmed. |
| `C018-I07` | Validate a restored backup and compatibility against an isolated database. Preserve live confirmed updates during ordinary code rollback. A recovery cutover and any confirmed data loss require separate owner authorization and evidence. |

## Limits and open decisions

The proposed initial aim is roughly five seconds of active movement
between the most recent successfully committed position sample and the
interruption. This depends on checkpoint sampling, dispatch and timely
commit. Scheduling or persistence delay can exceed the aim, and storage
failure leaves no fixed maximum. The metric is the age of the sample in
the latest confirmed checkpoint, including queue and write delay. Report
a missed target as degraded recovery evidence.

The normal persistence limits and checkpoint scheduling belong to C015.
Transfer deadlines are defined in C017. Drain deadlines, backup cadence,
retention, recovery point and time objectives are operator decisions
under [C025](C025-delivery-and-operations.md) requiring implementation
evidence. The position aim supplies no backup or public service-level
guarantee.

## States and errors

**Startup.** Start unready. Validate content and catalog references, the
applied schema and database identity, and that no prior world process or
its workers can still write. An operator-controlled single-process restart
must establish this exclusivity before admission. Initialize each authored
region and rebuild its runtime state. Resolve interrupted durable
operations from the current rows and receipts as applicable. Enable
admission only after the owning boundaries can verify requests and
placement. Return bounded unavailability while prerequisites fail.

**Runtime storage failure.** C015 may coalesce or defer routine movement
checkpoints within its bounded policy. Report the growth of the durability
gap. Continue in-memory work only where its inputs and current authority
are known. Decline new sessions, transfers or rewards that need unavailable
verification or commit. Fence affected uncertain states and attempt bounded
recovery when storage returns. For a transfer, resolve receipt or guarded
abort under [C017](C017-region-handoff.md). For a reward, follow the stable
result under [C016](C016-inventory-and-economy.md). Remain degraded or drain
when the required evidence cannot be established.

**Shutdown and restart.** Stop admissions, new transfers and new mutating
intentions at the declared cutoff. Resolve or definitively fail accepted
work, then request last eligible location samples for active characters.
Keep uncertain work identified and avoid overwriting it with a final
checkpoint. At the drain deadline, report which required facts were
unconfirmed and whether writers terminated. A degraded stop still
requires writer quiescence before restart. Hydrate a valid admitted
character from the newest committed current state and create fresh leases
and views under [C010](C010-accounts-and-sessions.md). A landing location
that cannot be validated under the admitted catalog blocks that
placement pending a reviewed migration or recovery decision.

**Backup recovery.** Restore the candidate to a disposable Origins
database. Check artifact integrity, compatibility, applied migrations and
relational constraints. Check durable positions, revisions, balances and
operation receipts against the recorded recovery point. Rehearse startup
and private admission. Record what would be lost compared with the
authoritative live data. Any cutover is a separate owner decision and is
outside this phase.

## Concurrency and security

The world runs one authority process. Its serializing boundaries record
stable identity and expected revisions under C015. Do not attach new
runtime owners while prior authority can still issue writes or its
outstanding database outcomes remain uncertain. Resolve conflicting
operations by their repository transactions rather than reconstructing
requests from network packets or prior views. Keep operator controls,
credentials and backup media separate from gameplay access. Use only
isolated Origins infrastructure and sanitized evidence under
[C023](C023-security-and-administration.md) and
[C024](C024-observability-and-capacity.md).

## Persistence and compatibility

| State category | Restart behavior |
| --- | --- |
| Character identity, latest durable region/position, progression and integer balance | Load current valid rows and revisions from C015. |
| Valid development credential verification, expiry and revocation | Recover only the persisted verification record under C010. Reauthenticate and issue a fresh runtime lease. |
| Committed transfer and reward receipts | Recover the durable outcome from its record and current authoritative state. Do not apply the historical effect again. |
| Pending in-memory intentions and DB work without a committed effect, unsaved movement, runtime health/cooldown/combat and AI state, AOI and network views | Do not reconstruct unrecorded effects. Rebuild the fresh simulation and hydrated character baseline under C004, C011–C014 and C009. |

Phase P09 proves location/session recovery with a real database. P10 adds
economic crash/retry evidence at the same durability boundary. Keep
schema and catalog keys compatible or use a reviewed migration. Ordinary
code rollback uses a compatible build or a reviewed forward fix without
overwriting newer confirmed player data.

## Acceptance and evidence

The ordered writer read supports controlled same-region rehydration after a checkpoint conflict. The real fixture verifies the retired lease, fresh lifetime and confirmed position. See [the repair evidence](../evidence/P08-PREDECESSOR-REPAIRS.md).

P07 exercised a local drain, reloaded a confirmed position after server
restart, and verified that a denied checkpoint left durable state intact. [P07 server evidence](../evidence/P07-AUTHORITATIVE-SERVER.md).

Use an isolated real PostgreSQL instance. Verify admission stays closed
on schema/catalog incompatibility and unavailable or unresolved storage.
Reproduce a clean drain with a final checkpoint, a degraded drain during
storage failure, and a hard stop with newer uncommitted movement.
Compare the rehydrated durable position and revision to recorded sampled
checkpoints and record actual age and loss scope. Interrupt a successful
transfer or reward after commit and before reply, restart, and verify
recovered placement and exactly one durable economic effect. Contrast
with a failure before commit without fabricating recovery of a volatile
event. Exercise an isolated backup restore and startup before any owner
considers a recovery cutover.

P09 covers complex recovery. Record the environment, commands, fault
points, provenance and results under [C026](C026-validation-and-agents.md).

## Planned implementation and evolution

P07 establishes the verified startup and repository boundary. P09 adds
location reconciliation, checkpoints, drain and restart fixtures. P10
validates durable reward recovery, and P13 consolidates recovery evidence.
The [operations guide](../OPERATIONS.md) records the planned operator
workflow. [ADR-0011](../decisions/ADR-0011-future-distributed-authority.md)
describes future cross-host fencing requirements.
