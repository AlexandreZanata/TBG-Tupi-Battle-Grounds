# C017 — Region handoff

**ID** — `C017`

**Version** — 0.1.0

**Status** — Partially implemented. P09 verifies local passage, terminal receipts and restart. P10 adds combat eligibility. Distributed authority remains pending.

**Owner** — Origins world authority and persistence maintainers.

**Consumers** — Region simulation, admission, session routing, replication, recovery, and client synchronization.

## Scope

Transfer the same durable character between the capital and outer forest
inside one server process. Preserve the single owner in
[C003](C003-identity-and-authority.md), region and passage eligibility in
[C005](C005-regions-and-navigation.md), and admission in
[C006](C006-aoi-and-replication.md). A future cross-host protocol is
specified separately in [ADR-0011](../decisions/ADR-0011-future-distributed-authority.md).

## Inputs and outputs

The source owner derives a passage candidate when authoritative movement
enters an authored trigger. Remaining inside the trigger does not start a
new attempt each tick. The server resolves the link against the validated
content catalog. It uses the current `WorldId`, `CharacterId`,
source `RegionId`, and applicable `SessionGeneration`. The destination
provides a reservation for a valid spawn pad within its capacity. Position
uses signed integer centimeters under [C004](C004-simulation-and-time.md).

The handoff coordinator assigns an opaque server-generated `TransferId`
with 128-bit UUID storage under [C015](C015-persistence-and-migrations.md).
The immutable write request binds the world, character and transfer ID to
the source and destination regions, expected `CharacterRevision`, and
validated destination coordinates. Record or compare the canonical
request fingerprint. A retry of the same operation uses the same ID and
fields. Client sequences, entity handles and view epochs are separate.

Outputs include rejected admission, a fenced in-progress operation, a
definitive committed or aborted receipt, and one authoritative route after
resolution. The resulting durable location and revision come from C015.
A new destination view uses reliable `RegionBegin` and a complete AOI
snapshot under [C007](C007-wire-protocol.md) and
[C009](C009-client-synchronization.md).

## Invariants

| Stable ID | Requirement |
| --- | --- |
| `C017-I01` | Allow one handoff attempt per character while active in a valid source. Recheck the actual source trigger, current control binding and C012 lifecycle eligibility at the owning boundary after earlier accepted effects are resolved. Destination rejection leaves source authority intact. |
| `C017-I02` | Reserve a valid destination pad, admission and bounded durable request/completion capacity before fencing the source. Charge the destination reservation and source residency under C006 until their respective transitions complete. A reservation creates no active entity or public destination row. |
| `C017-I03` | Fence old source intentions and checkpoint intake before dispatch. Resolve dispatched location work before selecting the transfer's expected durable revision. Keep the source route frozen while the outcome remains unresolved. |
| `C017-I04` | A committed handoff atomically moves the durable placement and increments its revision with a transfer receipt under the C015 source-region/revision guard. Only confirmed commit permits destination authority. |
| `C017-I05` | Serialize commit, retry and abort by locking the same location row and reading the transfer receipt before applying a write. Replaying the same request returns the recorded result with no reapplication. Reusing an ID for different fields is a conflict. |
| `C017-I06` | Treat ambiguous dispatch or commit outcome as fenced. Resolve it from the stored receipt or perform a guarded durable abort that advances the revision and writes a terminal aborted receipt. A timeout or an absent receipt alone confers no authority. |
| `C017-I07` | At the owner boundary remove the source entity and route, consume the destination reservation, and establish one destination owner and entity before publishing the new route. Fence stale source work and reset the active recipient's view through an advanced epoch. |
| `C017-I08` | Reconnect to the same character only after the route is known. Session replacement uses C010 lease fencing. A receipt replay cannot move a character that has since travelled or progressed. |

For [ADR-0076](../decisions/ADR-0076-continuous-island.md) city roads, a
validated shared boundary satisfies the source trigger in C017-I01. Its matching
walkable position satisfies the pad reservation in C017-I02. Region-local
coordinates may change across the operation while the durable world position
stays the same. The existing publication fence, admission checks and recovery
rules still apply.

## Limits and open decisions

Allow one logical location operation per character. An indeterminate
transfer permits one bounded reconciliation attempt for the same ID to
compete under the database lock, with no second independent write.
Use C006 limits for admission and reserved space and C015
bounds for asynchronous durable work. Propose a two-second monotonic
deadline from source fencing before the coordinator enters recovery.
This bounds the normal wait, while the outcome depends on database
availability. Keep at most one outstanding resolution operation for that
character. An unresolved reservation stays charged. Deadline tuning and
recovery load need P09 and P12 evidence.

An authoritative movement step can enter a trigger. C007 v1.1 carries
a reliable source-epoch notice for a pending transfer, a rejected
reservation or a confirmed abort. Passage completion follows a new
`RegionBegin` after durable commit. An already resolved movement intention
retains its original result. See [ADR-0019](../decisions/ADR-0019-passage-wire-profile.md).

## States and errors

1. In `Active(source)`, the source validates the passage and requests a
   destination reservation. Invalid links, blocked pads, full destinations,
   or failure of combat/respawn eligibility reject the attempt. Consume no
   durable transfer revision on this path.
2. In `Transferring`, freeze source movement and other mutations for the
   character. Keep its source membership while waiting so C006 can send
   truthful complete source views. New gameplay work is blocked. Retire
   undispatched obsolete movement checkpoints and settle any already
   dispatched location write before choosing the stable expected revision.
3. Lock the character location row and check the receipt under that lock.
   In the absence of a receipt, commit only if source region and expected
   revision still match. Make the location update and committed receipt
   durable in the same transaction. With confirmed commit, perform the
   route boundary and enter `Active(destination)`.
4. Proven cancellation before any transfer dispatch allows source
   restoration once prior location work is settled and no transfer can
   subsequently run. After dispatch, a timeout, connection loss or
   ambiguous result enters fenced recovery. If a matching receipt exists,
   follow its outcome. If it is absent and the source region/revision still
   match, reconcile by locking the same row and writing an aborted receipt
   while advancing the revision and preserving the stored source location
   in one transaction. The original transfer can win before this abort,
   in which case the resolver follows the committed receipt. If the abort
   wins, any old worker observes the receipt or loses the revision guard.
5. On a confirmed abort, release destination capacity and restore the
   source route and frozen pose at the authoritative boundary. The
   resulting durable revision becomes the baseline for future location
   work. If the database is unavailable, the source tuple changed without
   a matching receipt, or the receipt and location violate their
   invariants, keep the fence and report recovery under C018.

A confirmed destination commit survives runtime or client materialization
failure. Resolve from the confirmed placement with admission and rehydrate
through C018 when necessary. Prevent source reactivation. If an existing
connection cannot receive an authorized new view, close it under C008
and route its next successful attach from the authoritative placement.

## Concurrency and security

The coordinator serializes route publication and lease changes for the
character. Region owners continue their steps without waiting on the
database. Detect candidates after authoritative movement and recheck
eligibility at the next owner boundary after the prior tick's due combat
and economic effects under [C012](C012-combat-and-life-cycle.md). Later
queued work against the old route is resolved as stale or busy. Committed
rewards follow [C016](C016-inventory-and-economy.md) independently of
location writes.

For transfer and abort, lock the location row first, then resolve the
receipt in a separate Read Committed statement and guard the revision
under C015. Never let missing receipt alone authorize
a second active owner. An old checkpoint cannot overwrite the new region
or aborted revision. A late database response, close callback, reservation
message or buffered view is matched to its original operation and fence.
Clients have no authority to supply transfer keys, coordinates, or write
revisions. Admission and new route publication use the current lease
generation. During unknown ownership, a new handshake can receive bounded
temporary unavailability rather than activating a second entity.

A connected player's success does not require relogin. Preserve the current
logical session if eligible. Reserve the reliable barrier under
[C008](C008-transport-and-backpressure.md) before advancing its
`RegionEpoch` and sending the destination baseline. Remove old source membership at the same
authority transition. Source observers remove the old handle on the next
applicable full source view. Bytes already sent before a transition follow
the C008 transport rules.

## Persistence and compatibility

Persist location and receipts through C015. Reservations, fences, route
assignments, entity handles and packet sequencing are process-local. The
receipt records the original result for retries. Current location and
revision decide current placement. A committed receipt followed by later
legitimate updates is historical evidence and cannot restore old placement.
Abort may advance the location revision while leaving the previous durable
source coordinates unchanged. On restart, recover the latest durable
location and validate admission before publishing an entity under
[C018](C018-world-recovery.md). The local design does not write an
intermediate durable owner record.

## Acceptance and evidence

The isolated Linux PostgreSQL 19 and WebSocket fixtures at `805e6ee1`
and `163fd380` exercise a capital/forest round trip with one connection.
A locked location row kept the source visible and a competing handshake
received temporary unavailability. After the commit the observer dropped
the old generation and the client rejected a stale source intent. The
return created a new baseline and a replacement session controlled the
same durable character. [P09 evidence](../evidence/P09-HANDOFF.md)

The storage fixture checks invalid placement, unchanged replay, request
conflict, a terminal abort followed by a late commit request, stale
checkpoints and recovery after discarding the first committed completion.
A restarted server loads the latest confirmed placement. Live saturation
at the destination, fencing after an unresolved timeout, a concurrent
commit/abort race with both orderings, and abrupt interruption before
runtime publication remain open.

## Planned implementation and evolution

P09 implements the local coordinator across region owners, the C015
repository, session routing and replication. Keep database and clock I/O
outside the pure core. See [ADR-0010](../decisions/ADR-0010-local-region-handoff.md)
for the local decision. A future distributed authority mechanism requires
the additional durable fencing and failure tests in
[ADR-0011](../decisions/ADR-0011-future-distributed-authority.md).
