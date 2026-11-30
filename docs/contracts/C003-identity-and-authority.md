# C003 — Identity and authority

**ID** — `C003`

**Version** — 0.1.0

**Status** — Partially implemented. P06 covers domain identity and in-memory control fences.

**Owner** — Origins authoritative world server

**Consumers** — Simulation, sessions, region transfers, persistence, replication, and client synchronization

## Scope

Identify worlds, regions, characters, simulation entities, and current authority. Define the fences that let those domains reject stale effects. Public account identity, distributed authority coordination, credential storage, and the physical layout of persisted keys are outside this contract.

## Inputs and outputs

| Type | Meaning and scope |
| --- | --- |
| `WorldId` | Opaque stable domain identity for the one logical world holding a character. |
| `RegionId` | Opaque stable identity within a world. Region content keys are resolved into this type. |
| `CharacterId` | Opaque durable identity within a world, stable across sessions, regions and process restart. |
| `EntityId` and `EntityGeneration` | Identity and lifetime of a region-resident simulation entity. Resolve handles as `(WorldId, RegionId, EntityId, EntityGeneration)`. Despawn invalidates the handle. |
| `SessionGeneration` | Monotonic lease generation per character within a server lifetime. Stored with the server-held active connection binding and attached to queued intentions. |
| `RegionEpoch` | Monotonic generation of one session's client-facing region view. Reset its sequence domain by advancing the epoch on region change or an explicit view reset. |
| `CharacterRevision` | Monotonic durable location write revision within `(WorldId, CharacterId)`. Used for expected-location-revision checks and independent of ticks, leases and the wallet revision in [C015](C015-persistence-and-migrations.md). |

Inputs include an authenticated connection binding, an intention, an owning-region route, and applicable generations or revision. Outputs include an authoritative state transition, a route update, or a typed rejection. The client may name a public target by its entity handle.

## Invariants

| ID | Rule |
| --- | --- |
| `C003-I01` | Resolve the acting character and session generation from the authenticated connection. Actor fields supplied in a payload cannot change the actor. |
| `C003-I02` | Assign each active character exactly one simulation owner in one region. Give no region simultaneous active control during a handoff. |
| `C003-I03` | Durable IDs and protocol handles use domain values. ECS indices, vector positions, memory addresses and connection IDs have no domain identity. |
| `C003-I04` | Check the session lease at enqueue and again before application. Disconnect, reconnect, or a callback from an old session generation cannot control or unbind its replacement. |
| `C003-I05` | Fence effects by domain. Entity generation rejects stale entity handles, region epoch fences client projection, and character revision fences durable writes. None substitutes for another. |
| `C003-I06` | Resolve target handles only in the currently authorized world and region. Opaque entity and character IDs confer no access rights. |

## Limits and open decisions

Domain IDs and counters require explicit bounded representations and checked increment. Exact wire and database encodings belong to C007 and C015. Detect exhaustion and stop the affected allocation or lease rather than wrapping into a previously valid value. Foundation authority is single-process. Cross-host fencing is reserved for a future authority profile.

## States and errors

Character ownership progresses unassigned → active in a region → transfer fenced → active in an admitted destination or restored source. The registry publishes a new route atomically as part of owner transition. Lease states are inactive → current → revoked or expired. Distinguish invalid handle, stale generation, wrong region, stale revision, and temporarily unavailable ownership. Use a generic rejection at a public interface where detail would leak data.

## Concurrency and security

A single region owner applies mutations to its active entities. The session registry serializes lease replacement and route changes for one character. Queue items retain their lease generation so a racing replacement cannot revive an old command. No public snapshot includes credentials, private storage details, or durable revisions unless another contract grants that recipient explicit access.

## Persistence and compatibility

Persist stable domain identity and the character revision under C015. Session leases, in-flight ECS handles and view epochs are process-scoped and invalidated on restart. Recovery resolves a fresh runtime handle from durable character identity. Protocol evolution must preserve type boundaries and avoid unscoped numeric IDs.

## Acceptance and evidence

P06 core fixtures cover separate IDs and revisions, duplicate-character
rejection across regions, generation changes on entity reuse, and stale
leases and queued effects (C003-I02 through I05 within core). See
[P06 foundation evidence](../evidence/P06-FOUNDATION.md).

P07 adds authenticated connection binding and exercises session replacement,
including a late disconnect. P09 adds recovery and handoff tests for stale
durable revisions and one owner across success and failure. P10 exercises
target resolution within the authorized world and region.

## Planned implementation and evolution

P07–P09 exercise lease and region ownership at runtime. Multi-host designs
require a fencing contract. Refer to [architecture](../ARCHITECTURE.md)
and the [contract index](INDEX.md).
