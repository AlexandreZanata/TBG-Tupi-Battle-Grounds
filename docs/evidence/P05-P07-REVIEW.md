# P05 to P07 — independent review

An independent read-only review of the P05 contracts and the P06 and P07
code ran on 2026-11-30 against `phase/origins-game-base`, before P08 to
P10 were built on them. It read the core, protocol and server sources end
to end and did not build or run anything. Each finding below was checked
again by the phase that resolved it.

## Findings

| # | Severity | Finding | Where | Resolution |
| --- | --- | --- | --- | --- |
| 1 | High | Database health is a one-way process-wide latch. Any statement error on any connection trips it, after which checkpoints and admissions are refused forever while the process keeps running. | `persistence/mod.rs`, `persistence/config.rs`, `persistence/checkpoint.rs`, `persistence/identity.rs` | Per-connection liveness and operation-specific SQL outcomes. The same writer recovered after a real permission rejection. P10 separately verifies atomic rollback and reward replay after writer recovery. |
| 2 | High | The control lease and the transport binding are tied to a region-scoped entity handle, so a session cannot survive a region transfer or a respawn: later intentions are dropped silently. | `tbg-world-core` `entity.rs`, `region.rs`, `world.rs`; server `runtime/session.rs`, `runtime/mod.rs` | Stable connection binding is independent of the current regional lease. Sequencing and stale view tests passed. P09 verifies a real route switch. P10 verifies a durable respawn using the same connection. |
| 3 | High | The migration runner supports exactly one migration, and the runtime role lacks the grants that transfers and rewards need. Editing the first migration would break every existing database. | `persistence/schema.rs`, `migrations/0001-foundation.sql` | Numbered migration history and limited grants. The PostgreSQL v1 upgrade, gap rejection and grant checks passed. |
| 4 | Medium | A fenced checkpoint location is permanent. After one conflict the character cannot reattach, its entity stays in the world and no drain is clean. | `runtime/checkpoint.rs`, `runtime/mod.rs` | A fenced resident rehydrates from the ordered writer read. The real WebSocket reconnect used a new lifetime and the durable position. |
| 5 | Medium | Takeover, credential expiry, owner detach and server drain reach the client as the same close signal, or as a bare TCP close. | `transport/active.rs`, `transport/connection.rs`, `runtime/mod.rs` | P08 server `04ac0994` maps bounded lifecycle close reasons. Unit and real takeover checks passed. |
| 6 | Medium | Snapshot pacing is anchored on the previous flush with a floor equal to the production period, so delivery drifts and periodically skips a view. Derived from the code, not measured. | `transport/active.rs`, `runtime/session.rs` | P08 server `04ac0994` paces from write start. The focused flush-delay test passed. |
| 7 | Low to medium | A brief overload flag closes every attached connection that submits during catch-up. | `runtime/mod.rs`, `runtime/session.rs`, `transport/active.rs` | P08 server `04ac0994` retains the connection and sequences `Busy` for new admitted work. The focused queue test passed. |
| 8 | Low | The pinned catalog digest has no rebind path, so any content change makes an existing database incompatible. | `persistence/schema.rs`, `main.rs` | Exclusive catalog compare-and-set command. Real active-owner, expected-digest and invalid-placement rejection checks passed. |
| 9 | Low | Drain uses one five-second window where ADR-0013 describes two, and waits it out even when no checkpoint can succeed. | `runtime/mod.rs`, ADR-0013 | Separate ingress and storage drain windows. Unit tests exercise the cutoff and degraded result, and real denied storage remains unconfirmed. |
| 10 | Low | The P08 spec and C006 described as future work what P07 had already implemented. | `docs/phases/P08-MULTIPLAYER-AND-AOI.md`, C006 | P08 spec corrected with this record |

## What checked out

- No await and no unbounded queue inside the world tick.
- The checkpoint compare-and-set is correct, and an ambiguous commit is
  reported as unknown.
- SQL is static or parameterized with a pinned search path. No token or
  connection string reaches a log.
- The core has no clock, hash-map iteration or unseeded randomness.
- Takeover and stale-close races hold. No panic path was found on network
  or database data.

## Gaps recorded for the next phases

- P08: no client networking existed, the region number to region key
  mapping lived only in server code, and termination reasons were logged
  below the active level.
- P09: no passage trigger detection, destination reservation, transfer
  state or transfer persistence, and no wire form for a pending or
  rejected passage.
- P10: entities carried no health or life cycle, the creature was inert,
  the wire had no health, combat or reward results, and there was no
  settlement path.

## Limitations

This was a source review. It measured nothing and ran no test. The pacing
finding in particular is an analysis of the code.

[P08 prerequisite evidence](P08-PREDECESSOR-REPAIRS.md) records these repairs.
