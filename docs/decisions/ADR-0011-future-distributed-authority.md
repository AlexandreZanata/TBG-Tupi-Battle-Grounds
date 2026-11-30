# ADR-0011 — Future distributed region authority

**Status** — Planned beyond the Technical Preview. This records a design
constraint, with implementation and deployment decisions deferred.

## Context

In the preview, [C017](../contracts/C017-region-handoff.md) coordinates two
owners in one process. Across hosts, clocks differ and a process may keep
acting after a lease expires or a network path partitions. A timed lock
can help schedule recovery without proving exclusive authority. The
preview's local ownership tests offer no evidence for this topology.

## Planned boundary

Use a durable authority record for each transferred character scope
`(WorldId, CharacterId)`, with owner and a strictly increasing authority
epoch. An epoch is immutable for an assignment and never reused after
revocation, restart, or ownership change. Keep it separate from client
`RegionEpoch`, `SessionGeneration`, entity lifetimes, and durable location
revision. The authority store must serialize activation, revoke and
transfer against the expected owner and epoch.

Reserve destination capacity and a valid placement before publication.
A reservation has a stable transfer identity and eligibility metadata,
with its own expiry and recovery state. It cannot publish or mutate the
character. Prepare the durable transfer without granting duplicate
authority. Assign the destination and advance the authority epoch in
a single conditional decision with the applicable transfer outcome and
location update. Destination service begins after that assignment is
confirmed. Fence the old owner by rejecting its epoch at every
authoritative consumer. Commands, durable writes, routing, emitted views
and published outcome effects must all carry or validate the current
authority assignment. A write additionally checks the applicable durable
revision.

During a partition or ambiguous commit, stop processing affected work
that cannot prove its current assignment. A recovery worker reads the
durable assignment, reservation and transfer outcome. It finishes a
committed transition for the new epoch, or conditionally aborts a
still-prepared transition when the old expected assignment remains valid.
Retries use the same transfer identity and report the stored outcome.
Any recovery that changes an assignment advances the epoch. Expiring a
reservation can cancel uncommitted eligibility only under the current
authority guard, so it cannot erase committed ownership.

## Decision gates

Choose the durable coordination technology, fencing scope, reservation
release thresholds and topology only after representative evidence shows
that the local design needs expansion. Verify delayed and duplicate
requests, conflicting reservations, partitioned former owners, stalled
writers, crashes before and after commit, recovery collisions and client
view correctness. Trace stale-epoch rejection at each authority-bearing
boundary. Measure recovery time and observability separately. A lease
timer or two local worker tasks cannot establish distributed correctness,
high availability, or failover.
