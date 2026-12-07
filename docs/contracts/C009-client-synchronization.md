# C009 — Client synchronization

**ID** — `C009`

**Version** — 0.1.0

**Status** — Partially implemented. P08 verified native two-client movement. P09 and P10 cover passage, targeting and private reward state with scoped synchronization tests.

**Owner** — Origins client synchronization maintainers

**Consumers** — Client presentation, transport and input adapters, server replication, and multiplayer validation

## Scope

Defines the client projection of a complete authorized region view, remote
interpolation, local movement prediction, reconciliation, and recovery after
a view reset. The server remains authoritative for movement, targeting,
region transfer, combat, rewards and durable state. [C006](C006-aoi-and-replication.md)
owns view membership. [C007](C007-wire-protocol.md) owns wire representation.
[C022](C022-rendering-and-presentation.md) owns visible feedback and input parity.

## Inputs and outputs

| Input | Consumer behavior |
| --- | --- |
| Reliable `RegionBegin` | Establishes a newly authorized `RegionEpoch`, local entity handle and fresh view sequence domain. The next applicable full snapshot initializes the baseline. |
| Full snapshot | Supplies the epoch, monotonic view sequence, server tick, complete public AOI entity rows, `lastAppliedMoveSeq` for this epoch, and the session's `lastResolvedClientSeq`. Resolve entity handles with their lifetime generation under [C003](C003-identity-and-authority.md). |
| Reliable `IntentResult` | Correlates terminal acceptance or rejection with the client sequence in the active session. A receipt alone does not supply a position or a replacement baseline. |
| `ClimateSync` | Reconstructs the virtual clock and the bounded weather forecast for the current world and region epoch. [C029](C029-living-skies.md) owns its sampling, validation and presentation rules. |
| Local input and presentation clock | Produce intentions and client-only rendering samples. Render cadence is independent of [fixed simulation ticks](C004-simulation-and-time.md). |

Outputs are a complete projected entity set, local speculative movement and
remote interpolation samples, public sync status, and bounded intentions or a
resync request under C007/C008.

## Invariants

| Stable ID | Requirement |
| --- | --- |
| `C009-I01` | Apply a snapshot only to the epoch established by the active connection's reliable `RegionBegin`. Ignore older epochs and duplicate or regressive view sequences. Discard a future-epoch view until its reliable begin is observed. A gap caused by replacement of unsent snapshots does not invalidate a later complete view. |
| `C009-I02` | Atomically replace the public AOI entity membership with the newest applicable complete snapshot. Remove departed handles from the displayed set and interpolation samples on application. Require the local entity row for the playable baseline. Never present a partially parsed snapshot as an authoritative set. |
| `C009-I03` | Interpolate remote entities from samples for the same handle and epoch at a fixed delay behind accepted server ticks. Hold a known pose when no suitable later sample exists. The client never extrapolates remote movement beyond the newest authoritative sample. |
| `C009-I04` | Predict only the local character's movement from a confirmed baseline using shared movement semantics: the authority's rule of one integration of the held direction per tick ([C011-I02](C011-movement-and-map.md)). Count local fixed prediction steps, sample at most once per step and keep a bounded sequence journal that records the step of each sample. Run the baseline forward one step per tick up to the tick the newest local step is expected to reach, changing direction where each unconfirmed sample is expected to apply. Do not predict a character the authority keeps in place (climbing, defeated). The local clock drives prediction and presentation only. It never authorizes a server tick or an extra movement step. |
| `C009-I05` | On a newer complete snapshot, set the local authoritative position and retire movement included in its `lastAppliedMoveSeq` or terminally resolved within its snapshot-consistent `lastResolvedClientSeq`. The newest retired sample is the direction the authority holds at that baseline. Reliable rejections remove those intentions from prediction. Re-run the remaining timeline locally in sequence order. An acceptance receipt that preceded its resulting baseline does not prematurely retire movement history. A reconciliation that moves the prediction does not move what is presented at that instant: the difference fades out, and only a discontinuity beyond the teleport bound cuts. |
| `C009-I06` | A new epoch clears queued projection, prediction and interpolation from the old view, including teleport and passage discontinuities. Advance the view context without restarting the active session's wire sequence. A new session starts its own sequence and resynchronizes before sending fresh gameplay input. |
| `C009-I07` | Bound loss recovery. Freeze an incomplete or stale view, suppress interactions dependent on it, and ask for at most one outstanding rate-limited resync per view. Resume only after the new authorized begin and a complete baseline. A view readiness deadline bounds each continuous not-ready period regardless of successful heartbeats. |

## Limits and open decisions

- **Proposed movement history** — At most 64 pending movement intentions for
  the active epoch. When full, stop adding speculative steps and stop creating
  further movement intentions until reconciliation or resync releases space.
  Continue parsing existing reliable responses within C008 bounds. Resample
  held input after recovery without reissuing obsolete sequence numbers.
- **Proposed prediction timeline** — A sample taken at local step `s` is expected
  to apply at server tick `s + offset`. Each snapshot that retires an applied
  sample measures `offset` as its server tick minus that sample's step. The
  estimate moves only when twelve consecutive measurements (1.2 s) lie on the
  same side of it, and then by the least amount, so intents that arrive bunched
  or a tick late, or a step that fires on a tick boundary, change nothing on
  screen. Until the first measurement the client replays
  one step per unconfirmed sample. The replay is bounded by the movement history.
  [ADR-0058](../decisions/ADR-0058-held-direction-prediction.md) records why.
- **Proposed presentation blend** — The local character is drawn between its
  last two fixed-step predictions by the elapsed fraction of the current fixed
  step, on the engine's frame clock. A reconciliation error up to 300 cm fades
  out over 250 ms with an ease that starts and ends at rest. A larger error cuts.
  Receiving, stepping and presenting read one frame instant.
- **Proposed interpolation delay** — Two snapshot intervals, initially about
  200 ms at the [C006](C006-aoi-and-replication.md) proposed 10 Hz cadence.
  Interpolate using server ticks and retain at most four recent snapshot samples
  per view. Discard a departed entity from the samples at once. Client rendering
  may draw more or fewer frames per tick.
- **Proposed stalled-view signal** — No new usable snapshot for 500 ms in an
  otherwise active view marks it stale. Local monotonic time drives this
  display threshold. Transport deadlines and resync rate limits remain under
  [C008](C008-transport-and-backpressure.md). P08 validates thresholds and
  visual correction behavior under delayed and coalesced delivery.
- **Proposed outbound pacing** — The client stays inside the
  [C008](C008-transport-and-backpressure.md) inbound rate of 30 application
  messages/s (burst 40) on its own clock: it spends from a 27 messages/s bucket
  with a burst of 36, and intents other than steering leave four messages and
  one of the eight in-flight slots for held steering, which is sampled once per
  50 ms fixed step and is not retried inside it. An engaged auto-strike
  waits for a snapshot whose `lastResolvedClientSeq` covers the previous attempt
  before reading its ready tick, and retries a refused strike after four ticks.
  Retrying on each receipt kept refused strikes near 20/s, which with steering
  exceeded the C008 rate and closed Auto-Farm sessions as `RateLimited`.
- **Proposed view readiness deadline** — 2 s from an authenticated connection
  awaiting its first begin, a reliable begin that invalidates an active
  baseline, or entry into resync pending. Another begin or heartbeat while
  waiting does not extend the same deadline. Reset it on a playable complete
  baseline or a new connection attempt. On expiry, close the failed session
  and follow [C010](C010-accounts-and-sessions.md) reconnect behavior.

## States and errors

`Connecting → AwaitingRegionBegin → AwaitingBaseline → Active` is the path
to normal interaction. A newer reliable begin puts an active client back in
`AwaitingBaseline`. While awaiting baseline, hide obsolete entities and
present loading, transit, or recovery status from the reliable view state.
A stalled, inconsistent or locally unapplyable view enters
`ResyncPending`, freezes its last complete state and masks scene actions.
A completed resync advances the view epoch and repeats baseline initialization.
View readiness timeout closes the unusable connection even if heartbeats
respond. Timeout or disconnection displays recoverable connection status and
returns through a fresh connection, with C010 retaining authority over session
recovery.

A complete newer snapshot may skip coalesced view sequences. A rejected target
or movement intent takes its bounded protocol error path. An on-wire malformed
message follows C007's failure policy. A valid snapshot that cannot be applied
to the local view follows the bounded resync path. Do not merge partial rows
or guess new membership while recovering.

## Concurrency and security

Serialize view application, local input history retirement, and presentation
handoff per active connection. An async callback for an old connection or
epoch cannot update the current view. Bind movement replays to the accepted
epoch and lifetime. Clear prior view queues on transfer while processing
applicable session-scoped reliable receipts according to their domain.
Prediction replays are local operations. WebSocket delivers sent bytes in
order, and the foundation sends no duplicate application-level movement
intent across reconnect. If the transport failed during a send, establish
a fresh session and baseline before resampling held input.

## Persistence and compatibility

The projected AOI, interpolation buffer and pending prediction history are
transient. Never persist a speculative position or local sequence as durable
character state. Reconnect establishes a new authorized view from server
state. Snapshot interpretation is compatible only with the accepted protocol
and gameplay catalog identities under C007 and
[C014](C014-content-and-assets.md).

## Acceptance and evidence

P08 verifies complete view replacement, interpolation, receipt and watermark reconciliation, readiness timeout and lease sequencing through focused client fixtures. Desktop target parity remains pending.
See [P08 evidence](../evidence/P08-MULTIPLAYER.md).

- Apply a full view with a skipped sequence after coalescing and verify that
  missing handles disappear, while an old epoch, duplicate sequence or partial
  view never mutates membership.
- Use a delayed acknowledgement fixture. Reconcile two local inputs when a
  server position differs, includes one input, rejects another, and a
  reliable acceptance arrives before its matching authoritative snapshot.
  Verify retired input is never replayed and visible correction never
  commits an authoritative outcome.
- Exercise remote interpolation at two render cadences and demonstrate that
  missing newer samples hold the most recent authoritative pose. Force a
  stalled view and history saturation to show bounded memory, suppressed
  interaction, and a single resync pending per view. Keep heartbeats active
  without an applicable initial or resync snapshot and verify the readiness
  deadline closes the unusable connection through C010.
- Exercise teleport, passage, reconnect, and a late callback. Compare fresh
  state to the server view and verify scene loading and resume cases under
  C022. P04 defines the contract. Runtime fixtures and target evidence are
  pending.

## Planned implementation and evolution

P08 implements client projection, interpolation and prediction in the planned
`tbg-world-client` crate against the real wire. P09 exercises passage and
authority transition, and P11 collects desktop presentation proof. Optional
adaptive interpolation or delta baselines require an updated C006–C009
compatibility decision and comparable observed evidence.
