# ADR-0010 — Local region handoff and durable decision

**Status** — Accepted for P05 design. Implementation evidence is pending.

## Context

The preview has two regions inside one world process. Crossing a passage
changes simulation ownership and stored placement. A lost transaction
reply can leave the original caller unsure about ownership. Session
takeover, delayed location checkpoints, saturated regions and restart
must preserve one current character.

## Decision

Use the source-fenced handoff in
[C017](../contracts/C017-region-handoff.md). Validate destination admission
and reserve its pad and capacity before disabling source mutation. Finish
any dispatched location work before choosing the transfer revision.
Use one stable server-generated transfer ID and one PostgreSQL
transaction to compare-and-swap placement and store its terminal receipt
under [C015](../contracts/C015-persistence-and-migrations.md). A confirmed
destination commit is the durable decision. Publish destination authority
at an owner boundary with source deactivation and fresh recipient view.

Resolve uncertain results through the same character location row's
serialization order. If the original outcome is unknown and the row still
matches the expected source, a guarded abort competes with the original
commit under the same lock. The abort preserves stored source placement,
advances the revision and commits its own terminal receipt. Either winner
fences late workers. Keep the character fenced if the database is
unavailable or the evidence conflicts.

## Consequences

A short passage can pause local control. Source and destination capacity
are both accounted for while the operation is pending, with one or zero
active mutable owners. Runtime publication follows durable commit, so
restart can recover a committed destination even when the old route was
never switched. Ready state and controlled restart follow
[C018](../contracts/C018-world-recovery.md).

The runtime holds one process-local reservation and transition per
character. PostgreSQL resolves durability but does not replace runtime
admission or presentation sequencing. The normal client sequence and
session generation remain separate from the transfer ID. P09 must test
both commit/abort orders, reconnect during passage, stale checkpoints and
restart after commit using real isolated PostgreSQL. Changes to the
client-visible status may require a reviewed C007 revision.
