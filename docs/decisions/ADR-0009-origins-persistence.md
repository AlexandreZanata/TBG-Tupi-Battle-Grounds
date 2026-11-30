# ADR-0009 — Origins persistence and settlement

**Status** — Accepted. [P07 evidence](../evidence/P07-AUTHORITATIVE-SERVER.md)
records local migrations, credential and position recovery, and guarded
checkpoint failure. Transfer and settlement verification remain with P09
and P10.

## Context

An Origins character must survive reconnect and controlled restart, preserve
the last valid stored location, and receive one qualifying defeat reward.
The established boundary is an isolated PostgreSQL 19 database and an
authoritative fixed-step Rust server. Classic has its own SQLite data and
release procedures. Region ticks need bounded storage work with an explicit
unavailable outcome when the database cannot commit.

## Decision

Keep live simulation in process and put durable identity, credentials,
location, transfer receipts and economic receipts in the dedicated
Origins database. Number migrations and check schema and content identity
before enabling admissions. Provision a separate migration owner and runtime
role. Allow test setup only against a disposable Origins database.

Make location conditional on both owning region and expected durable
`CharacterRevision`. Checkpoint captured position approximately every five
seconds while moving under normal successful writes. This is a target for
P09/P12 measurement. Serialize location changes on their character row.
A transfer writes a terminal receipt atomically with the associated
revisioned placement. Reconcile an unknown transfer under that same
location lock and a fresh receipt query. [C015](../contracts/C015-persistence-and-migrations.md)
and [C017](../contracts/C017-region-handoff.md) own precise conditions.

Store the wallet and its independent economy revision in separate rows.
A qualifying C012 defeat has a stable, server-authored `DefeatEventId`.
Use the world-scoped identity as the unique receipt key and bind the exact
canonical beneficiary and operation payload. An immutable result receipt
and wallet effect commit together. Recover already committed results by
the original key. [C016](../contracts/C016-inventory-and-economy.md) owns
the canonical payload and response policy.

Use PostgreSQL Read Committed, explicit row locks, separate
post-lock receipt queries and uniqueness constraints for the scoped
transactions. Require local WAL flush for durable success and keep SQL
workers outside the simulation tick. Preserve nonreplaceable request and
completion capacity and leave oversubscribed new work unaccepted.
[PostgreSQL 19 transaction isolation](https://www.postgresql.org/docs/19/transaction-iso.html#XACT-READ-COMMITTED) ·
[Row locking](https://www.postgresql.org/docs/19/explicit-locking.html#LOCKING-ROWS) ·
[WAL settings](https://www.postgresql.org/docs/19/runtime-config-wal.html)

## Alternatives and consequences

Persisting every tick would couple simulation capacity to storage load
and force more write traffic than the preview's location target requires.
An authoritative in-memory economic balance would lose confirmed effects
on restart. A cross-host controller needs an independent fencing and
recovery design before use. Use the single-process authority and separate
the location and economy revision domains.

Position and combat state newer than the last successful stored baseline
can be lost, as specified by [C018](../contracts/C018-world-recovery.md).
If a process loses the only volatile uncommitted defeat intent, the
preview has no durable event from which to recover an award. A process
or network interruption after commit can still recover the receipt and
balance. No success is acknowledged when the outcome remains uncertain.

P07 must demonstrate real isolated migrations and character/credential
restarts. P09 must demonstrate transfer, abort and recovery around an
obsolete location revision. P10 must demonstrate atomic reward commits,
repeat safety and failure cases. P05 establishes the design only.
