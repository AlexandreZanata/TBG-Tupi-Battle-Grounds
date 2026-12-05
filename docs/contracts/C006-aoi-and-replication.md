# C006 — AOI and replication

**ID** — `C006`

**Version** — 0.1.0

**Status** — Partially implemented. Initial occupancy and view budgets remain proposed.

**Owner** — Origins region replication maintains each recipient's area of interest (AOI).

**Consumers** — World simulation, admission, transport, client synchronization, and capacity validation.

## Scope

Select and replicate the live public view of one region for one authenticated recipient. The Technical Preview uses an incremental spatial grid and complete AOI snapshots. Adaptive rates, delta compression, acknowledged delta baselines, and views spanning multiple regions are future profiles.

## Inputs and outputs

Inputs are the recipient's authoritative position and lease, the active region and `RegionEpoch` from C003, public entity projections, and authoritative gameplay relevance. Resolve a row by its scoped `(WorldId, RegionId, EntityId, EntityGeneration)` handle. Content references resolve through the negotiated C014 catalog revision.

The region owner publishes a complete public entity set from one completed tick. C007 encodes the snapshot with its epoch, `viewSeq`, tick and recipient reconciliation markers. The reliable `RegionBegin` identifies the current region. The same snapshot replaces the recipient's previous complete entity set. C008 owns transport scheduling and C009 owns the client apply procedure.

## Invariants

| Stable ID | Requirement |
| --- | --- |
| `C006-I01` | Index each live replicated entity in its current region cell by its full generation-aware handle. Insert on spawn, update on move across cells, and remove on despawn or handoff before projecting the completed tick. |
| `C006-I02` | Compute geometric membership from authoritative horizontal positions and recipient-specific hysteresis. Include the recipient and relevant public entities whose current actions can affect that recipient, even when their positions fall outside the geometric band. |
| `C006-I03` | Emit the complete relevant set in canonical ascending `(EntityId, EntityGeneration)` order with at most one live generation per `EntityId`. The client replaces the set within the current epoch and removes every absent handle. An omitted row has no meaning as a partial update. |
| `C006-I04` | Use the reliable region-begin barrier from C007 to establish an epoch and clear prior membership. A snapshot from a superseded epoch or with a non-increasing `viewSeq` cannot change the current set. |
| `C006-I05` | Keep credentials, inventories and internal state outside public rows. Only C007 recipient-scoped synchronization metadata accompanies the public view. |
| `C006-I06` | Enforce admission before creating or transferring replicated state. Active, retained, and reserved occupants count against the appropriate limits. A concentrated crowd cannot produce a truncated snapshot or hide an effective attacker by exceeding a view budget. |
| `C006-I07` | When a complete view cannot be represented, fail closed and expose the fault to operations. Never send a partial set as complete. |
| `C006-I08` | ADR-0047: a row shows a custom look only as ordinal 3; its 48-byte recipe never rides a snapshot. After each published view, send one C007 `Appearance` notice per custom-look entity in that view and revision the connection has not received in the current epoch, oldest sighting first, at most eight per session per tick, on a notice credit separate from receipts and controls. A view reset forgets what the connection received, as the client drops its recipes with every `RegionBegin`; a new connection starts empty. |

## Limits and open decisions

| Preview parameter | Proposed initial limit |
| --- | --- |
| Grid cell side | 32 m, or 3,200 C004 coordinate units. |
| New geometric member | Within 48 m of the recipient, inclusive. |
| Retained geometric member | Keep through 56 m, inclusive, while the handle remains eligible. |
| Snapshot cadence | One due opportunity every second completed 20 Hz simulation step, nominally 10 Hz. |
| Region admission | At most 64 resident characters and 128 live replicated entities per region, with reservations charged against the same limits. |
| Serialized view | Up to 128 rows. Each C007 row is at most 64 encoded bytes and the complete message including headers is at most 9 KiB. |
| Appearance notices (ADR-0047) | At most eight per session per tick, eight queued; a session remembers up to 512 delivered looks before forgetting those outside its view. |

Compute cell coordinates with floor division, including negative centimeters, and evaluate radius comparisons using widened checked integer arithmetic. Query cells intersecting the outer radius and then apply exact membership rules. Keep an authoritative relevance set for threats that bypass the geometric query. C012 determines specific attack, hazard and encounter eligibility. The 56 m radius retains previous members only, so a newly geometric candidate at 52 m waits until it enters the inner band or becomes gameplay-relevant.

A disconnect-retained character is resident until deactivation. Count each character toward both the character and replicated-entity ceilings. Count each new spawn and each destination reservation before publishing the entity. The source remains charged until the ownership switch releases its live slot. At maximum occupancy, reject new admission or defer optional spawns before they become effective. This region ceiling also bounds a single-cell crowd, where spatial indexing cannot reduce the number of relevant neighbors. C024 owns the independent process connection budget. Review all tuning in P12 before expanding it.

## States and errors

A recipient waits for region begin, receives the first complete view, and then accepts newer complete views for that epoch. A new epoch clears geometric history and resets snapshot sequencing. Cells and history are cleared when the recipient leaves. A spawn, movement or despawn affects the next due projection built from the committed tick.

Return an admission or spawn rejection when no safe slot can be reserved. A configuration or encoder mismatch that exceeds the wire envelope fails projection and triggers operational reporting with the C008 disconnect or C009 resynchronization path as appropriate. The normal path stays within bounds by admitting only representable entities.

## Concurrency and security

The owning simulation mutates the grid and position index on the same regional stream. The projection reads one consistent committed tick. Resolve forced relevance from effective attack or hazard relationships owned by the simulation. The projection filters private state before serialization and uses the recipient's authenticated route. Hysteresis follows the prior committed server projection and does not depend on which snapshots reached the client. Snapshot overwrite and queueing occur after projection under C008.

## Persistence and compatibility

The grid, hysteresis membership and snapshot counters are process-local. Rebuild them from current authoritative positions on activation or restart and issue a new region epoch at the view boundary. Catalog revisions and row variants follow C007 and C014. A schema change that alters row size, ordering, or omission semantics requires a protocol compatibility review.

## Acceptance and evidence

The P08 fixtures verify geographic hysteresis, complete views, threat relevance, and occupancy with charged reservations. P09 and P10 exercise passage and combat reasons.
See [P08 evidence](../evidence/P08-MULTIPLAYER.md).

P06 core fixtures cover negative cell boundaries, movement and despawn,
inclusive entry and exit thresholds, forced relevance and the concentrated
64-character admission limit. Wire fixtures cover a 128-row complete view
and stale view rejection by the pure acceptance helper. See [P06 foundation evidence](../evidence/P06-FOUNDATION.md).

P08 integrates views in server and client and exercises snapshot cadence,
absence removal and stale views across a live session. P09 exercises
transfer reservations. P12 measures bandwidth, membership size and update
cost for distributed and concentrated clients.

## Planned implementation and evolution

P08 integrates the core spatial index and complete-view codec into the
runtime. Enable adaptive rates or a delta profile only after measuring the
baseline and specifying acknowledgement, resynchronization and bandwidth
rules. Refer to [ADR-0007](../decisions/ADR-0007-region-aoi.md),
[identity](C003-identity-and-authority.md), [simulation](C004-simulation-and-time.md)
and the [contract index](INDEX.md).
