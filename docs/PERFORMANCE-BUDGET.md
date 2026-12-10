# Origins preliminary performance budget

Every value here is a proposal for the two-region Technical Preview until
its owning contract is verified. The goal is to preserve deterministic
simulation and bounded work under a representative workload. No benchmark,
platform certification, or supported player count follows from this design.
See [C024](contracts/C024-observability-and-capacity.md) for telemetry and
evidence.

## Runtime targets

| Budget | Proposed foundation value | Why and where it is defined |
| --- | --- | --- |
| Simulation | 20 Hz, fixed 50 ms, step processing p95 < 20 ms and p99 < 35 ms | [C004](contracts/C004-simulation-and-time.md) holds logical steps fixed. [C024](contracts/C024-observability-and-capacity.md) defines the separate time and lag distributions. |
| Process admission | 128 authenticated connections, 16 pending handshakes | [C024](contracts/C024-observability-and-capacity.md) bounds steady and pre-auth runtime work. Per-connection timeout and admission remain separate. |
| Region admission and public population | 64 admitted or reserved characters and 128 active replicated entities per region | [C006](contracts/C006-aoi-and-replication.md) keeps a full AOI representable and admission explicit when actors concentrate. |
| Spatial and snapshot inputs | 32 m cells, 48 m enter radius, 56 m exit radius, 10 Hz complete AOI snapshots | [C006](contracts/C006-aoi-and-replication.md) bounds membership and uses hysteresis to reduce boundary churn. Region rules still cover any entity that can affect the viewer. |
| Message size | Client message ≤ 512 B, reliable server control ≤ 1 KiB, full snapshot ≤ 9 KiB and 128 public rows | [C007](contracts/C007-wire-protocol.md) defines pre-decode bounds and the encoded maximum. |
| Per-connection queue | 16 reliable outbound entries, 1 replaceable snapshot, 8 pending inbound entries | [C008](contracts/C008-transport-and-backpressure.md) keeps terminal outcomes reliable and supersedes only complete unsent snapshots. |
| Per-connection traffic and intake | 30 inbound messages/s, burst 40, at most 2 intentions consumed per tick | [C008](contracts/C008-transport-and-backpressure.md) limits continuous traffic and accumulated command work. |
| Per-connection egress | Snapshot 90 KiB/s sustained, with at least 100 ms between snapshot sends. Reliable egress 32 KiB/s sustained, burst 16 KiB. | [C008](contracts/C008-transport-and-backpressure.md) paces both paths before WebSocket framing. |
| Distributed payload target | p95 ≤ 32 KiB/s downstream application payload per authenticated client | [C024](contracts/C024-observability-and-capacity.md) measures complete one-second steady-state windows on the declared distributed route. |
| Persistence work | Bounded jobs and completions with reserved capacity for nonreplaceable operations | [C015](contracts/C015-persistence-and-migrations.md#limits-and-open-decisions) owns storage caps, reserves and checkpoint timing. |
| NPC and process memory | At most 32 due noncritical AI decisions per region/tick, with one pending per eligible entity. At most 256 MiB warm server RSS during the declared initial workload. | [C024](contracts/C024-observability-and-capacity.md) bounds work and requests separate DB/host evidence. C013 later specifies eligible deferral. |

The maximum sustained snapshot egress from the proposed encoded envelope
and pacing limits is 9 KiB × 10 sends/s = 90 KiB/s per connection. A token
bucket and at least 100 ms between snapshot sends prevent catch-up bursts.
Add the reliable egress bucket of 32 KiB/s sustained with a 16 KiB burst.
The nominal combined sustained ceiling is 122 KiB/s per connection before
WebSocket framing, or 15.25 MiB/s across 128 connections each sending at that
ceiling. P12 measures actual throughput. Report completed encoded envelope
bytes, including application headers, separately from local interface bytes.

The named per-connection queues can hold up to 29 KiB of complete encoded
envelopes, or 3.625 MiB across 128 connections. [C008](contracts/C008-transport-and-backpressure.md)
additionally accounts for one frame held by the reader and one by the writer,
for a proposed 38.5 KiB per-connection frame budget including the queue slots.
These bounds exclude allocator overhead, OS buffers, the handshake population,
region state and asynchronous persistence. Measure warm process RSS separately,
including runtime overhead, and record backpressure, coalescence, admission
rejection and queue saturation.

For visual payload, resident assets, draw submissions and frame timing use
[C022](contracts/C022-rendering-and-presentation.md#limits-and-open-decisions).
Headless bots exercise server and transport behavior. Platform performance
and parity require tagged graphical-client evidence.

## P12 scenarios and report

After correctness gates, use the same real WebSocket authentication and
intention paths as a client. Start locally with **at most 25 bots for up to
60 seconds in one representative attempt** if the required host and
environment are available. The initial *distributed* reference route spreads
bots between the capital and forest cells, moves at a declared cadence, and
includes the normal creature interaction if the implementation is ready.
Record the route and occupancy so later runs can reproduce it. A concentrated
alternative intentionally drives admission, membership and queue behavior near
a shared region area. State which scenario was run and which ones remain
pending.

The harness accepts a literal loopback address, between one and 25 private
development credentials, a seed and up to 60 seconds. Its scenario and
distribution flags select the real-wire routes below.

| Scenario | Setup and observation |
| --- | --- |
| `spread` | Seeded exploration. The split distribution sends part of the population through the authored passage while other clients stay in the capital. |
| `concentrated` | Keep the population in the capital. Observe view size, ingress and queue high-water marks. |
| `passage` | Use the catalog route in an ordinary authenticated session. Count confirmed region changes. |
| `reconnect` | Use the same issued credential after a controlled disconnect. Count new admissions and resumed snapshots. |
| `slow-reader` | Pause receipts for a selected peer. Count expected disconnects and check that other clients continue to progress. |

Future workloads require separate authorization. Start the 50-client
profile with 25 clients intended for each region, then use 50 in the
capital to measure concentration separately. The 200-client offered
profile exceeds one process's current admission ceiling. Use it to
measure bounded rejection under those limits when authorized, and
qualify a topology separately before requesting 200 simultaneous
admissions. The 1,000, 5,000 and 10,000 profiles require distributed
generators, an approved topology and individual evidence.

For each run, record UTC interval, commit, toolchain/build profile,
hardware, process and DB layout, dataset/configuration, exact command,
seed, bot movement distribution, offered vs admitted population and
duration. Report CPU/RSS/interface traffic, application bytes and RTT,
per-region p50/p95/p99 tick processing and lag with sample counts, AOI
occupancy, queue peaks, coalescence, AI backlog, DB outcomes, disconnections
and rejection classes. Explain any bottleneck and margin to the declared
criteria. When a prerequisite is unavailable, record the precise reason
and intended command in the phase evidence. Retain only non-sensitive
aggregates according to [C023](contracts/C023-security-and-administration.md),
[C024](contracts/C024-observability-and-capacity.md) and
[C026](contracts/C026-validation-and-agents.md).

The [first measured split route](evidence/P12-LOCAL-LOAD.md) admitted eight
bots for 45 seconds. It observed 913 world steps, a 3 ms p95 and 5 ms p99
processing upper bound, and 1,010 B/s p95 downstream per client. Those
observations apply to the declared local workload. P13 reused that measurement
for the same runtime and fixture inputs. The [foundation report](evidence/ORIGINS-FOUNDATION-REPORT.md)
records transport correctness and the remaining concentration gates.

## Native NPC dialogue

[ADR-0074](decisions/ADR-0074-npc-spoken-dialogue.md) proposes up to 64 MiB
of compressed NPC dialogue, one playing NPC line, a 12-clip decoded
working set and at most six region-change prewarm requests. The native
decoder limits compressed file size and decoded duration. The review
generator reports recorded size independently of the approved package.
