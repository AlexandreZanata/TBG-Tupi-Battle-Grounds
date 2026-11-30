# C024 — Observability and capacity

**ID** — `C024`

**Version** — 0.1.0

**Status** — Partially implemented. P07 through P10 expose bounded runtime, transport, passage, encounter and reward metrics on the private operator listener. P12 adds bounded private world, region, RTT and storage distributions. Capacity evidence is scenario-specific.

**Owner** — Origins server operations and performance maintainers

**Consumers** — Region runtime, transport, persistence, admission, the P12 local load harness, and release reviewers

## Scope

Defines private runtime measurements, bounded metric dimensions, proposed
process and AI budgets, and the evidence necessary to describe capacity for
one workload. Client graphics budgets are in
[C022](C022-rendering-and-presentation.md#limits-and-open-decisions).
This contract does not authorize public load, a production environment,
new distributed services, or a capacity claim before measurement.

## Inputs and outputs

- Trusted measurements from the region scheduler, transport and admission,
  persistence boundary, and local OS CPU/RSS/interface counters.
- Region measurements distinguish processing time for a completed step and
  scheduling lag from its monotonic due time to actual start. Lag samples
  identify catch-up and overload rather than extending the fixed step.
- Queue depth/high-water values, snapshot replacement, payload size,
  event counters and duration histograms are bounded aggregates. A private
  operator export and a reproducible per-run evidence report are consumers.
- The local harness records offered and admitted connections, scenario
  shape, failures, and timing. Real WebSocket clients use ordinary
  authenticated routes and server admission policy.

## Invariants

| Stable ID | Requirement |
| --- | --- |
| `C024-I01` | Record tick processing time and scheduling lag as separate monotonic duration distributions, with sample counts and p50/p95/p99. A delayed wake-up, late tick, catch-up and overload rejection stay observable. |
| `C024-I02` | Track active and pending connections, admission outcomes, active/reserved characters, active public entity counts, AOI row counts, complete encoded envelope sizes, ingress/egress and protocol errors, queue depth/high-water, and overwritten unsent snapshots. A queued or coalesced snapshot is not a sent snapshot. |
| `C024-I03` | Record transport RTT from server-measured round trips, DB queue/wait and operation latency, DB error/result, and timeout/disconnect causes as bounded aggregate families. Report CPU and RSS for the server process and keep PostgreSQL usage distinguishable. |
| `C024-I04` | Export runtime telemetry on a private operator surface. Labels and buckets are chosen from bounded server-side sets. Never label or log by player, connection, session, entity, address, token, unbounded request ID or raw error text. A client report never supplies authoritative performance data. |
| `C024-I05` | Enforce documented admission and work budgets before queueing unbounded work. Saturation, deferred noncritical AI work and rejection require explicit visible counters. Keep accepted effects and scheduled authoritative combat under their owning contracts. |
| `C024-I06` | Capacity statements identify tested distribution, configured caps, runtime/host setup, observed errors, and margin to declared service criteria. Distributed and concentrated loads are separate scenarios. Extrapolation beyond a measured scope remains a hypothesis. |

## Limits and open decisions

All values below are **proposed foundation defaults**, pending P12 evidence
and review. Overload must still honor [C004](C004-simulation-and-time.md).
Measurement conditions and analytical ceilings are in
[Performance budget](../PERFORMANCE-BUDGET.md).

| Process or measurement budget | Proposed value and rationale |
| --- | --- |
| Pending handshakes | At most 16 per process. This bounds pre-authentication work independently of the active population. Handshake duration and traffic limits remain under C008/C010. |
| Authenticated connections | At most 128 simultaneous authenticated connections per process. This aligns with two regions' proposed character budgets. [C006](C006-aoi-and-replication.md) still owns actual admission and entity limits. A free connection slot is no guarantee of a regional reservation. |
| NPC decision work | At most 32 due noncritical decisions per region per tick, with one pending decision per eligible entity. Service oldest due work first with a deterministic tie-breaker and count delayed decisions and their oldest age. This bounds planning work as the populated entity set grows. C013 specifies which decisions are deferrable and the appropriate delay or fallback when stale. |
| Warm server RSS | At most 256 MiB during the declared initial workload, including game state, connection queues, and allocator/runtime overhead. Measure PostgreSQL separately. Record warm baseline and peak RSS so growth does not disappear into an average. |
| Tick processing at 20 Hz | p95 < 20 ms and p99 < 35 ms during a declared steady-state scenario, with lag and missed deadlines also reported. The 50 ms fixed step leaves proposed time for scheduling and concurrent transport/storage work. |
| Distributed downstream payload | Target p95 ≤ 32 KiB/s across authenticated clients' complete one-second steady-state windows. Count complete encoded snapshot and reliable envelopes including application headers, before WebSocket framing. This is a measurement target for the declared distributed route. Report the C008 egress ceilings and actual interface bytes separately. |

Metrics allow only the two configured preview region labels and a bounded
closed set of protocol families, persistence operations and outcome classes
where relevant. Aggregate latency histograms with fixed buckets appropriate
for tick, RTT and DB times. Exact bucket definitions, exporter implementation
and host spec are deferred to P12. Sample NIC and process usage alongside
application payload so transport and instrumentation overhead remain visible.

## States and errors

The runtime exposes healthy, delayed, overloaded and draining conditions.
When a hard limit is full, admit no extra work under that limit, increment
the correct rejection or deferral counter, and retain the authoritative state.
Existing timing and queue rules determine the outcome. On DB failure, expose
DB health and result metrics without treating uncommitted state as committed.
A private exporter outage is observable and cannot block a region tick or
make a failed observation count as passing.

## Concurrency and security

Observe counters at their owning runtime boundaries. Keep sampling and
export outside the simulation, with bounded work for metrics and queues.
Tick processing uses elapsed process-local monotonic time around the region
step, including preparation of its outputs. Asynchronous storage waits and
network delivery are measured separately. Maintain constant-time counter
updates or bounded sampling. Export and local load execution follow the
operator isolation and secret-handling rules in
[C023](C023-security-and-administration.md). Never generate load against
Classic or public services.

## Persistence and compatibility

Runtime counters are per-process observations and may reset after restart.
Persist only approved, sanitized evidence artifacts under
[C026](C026-validation-and-agents.md). A report identifies measurement
configuration and definitions so a new histogram scheme or workload does not
silently compare against old evidence. Telemetry cannot replace durable
revisions or economy receipts.

## Acceptance and evidence

P07 verified private metrics routing. P08 added aggregate views, AOI rows,
backlog, snapshot bytes and step and scheduling timing. The P12 Linux
PostgreSQL 19 fixture at `9290c3a4` forced an authentication lock timeout
while the world kept stepping, then admitted the credential after recovery.
It checked the aggregate result and absence of the test token in metrics.
Focused tests separate processing from scheduling delay and exercise the
bounded histogram and workload configuration. [P07 evidence](../evidence/P07-AUTHORITATIVE-SERVER.md) · [P08 evidence](../evidence/P08-MULTIPLAYER.md) · [P12 evidence](../evidence/P12-LOCAL-LOAD.md)

P12 recorded one split route with eight bots for 45 seconds on Linux.
The world step p95 and p99 upper bounds were 3 ms and 5 ms. The report
records sample counts, scheduling lag, CPU, RSS, payload, host traffic,
queue high-water marks and clean drain for that exact source and workload.
Those observations establish the measured scenario's scope.
[P12 measurements](../evidence/P12-LOCAL-LOAD.md#one-local-workload)

Live concentrated admission, sustained socket backpressure with slow
readers, and handshake and work queue saturation require separate
evidence. Record exporter failures and the process boundary for counters
observed across restart. Any separately authorized preview repeat keeps
the P12 ceiling of 25 bots for 60 seconds and records its source,
configuration, workload, resource use and outcome. Profiles with 50,
200 or more connections require their own authorization and measured
evidence.

## Planned implementation and evolution

P07–P10 add bounded observations at actual transport, region and persistence
boundaries. P12 uses the `tbg-world-loadtest` crate, private export,
and local process measurements to guide tuning. Revisit any limit through a
contract and evidence update. Further scaling requires measured headroom,
representative concentrated tests, and new authority/operational evidence.
