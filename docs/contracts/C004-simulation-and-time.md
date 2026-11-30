# C004 — Simulation and time

**ID** — `C004`

**Version** — 0.1.0

**Status** — Accepted design with proposed initial tuning

**Owner** — Origins simulation maintainers

**Consumers** — Region scheduler, gameplay, replication, persistence adapters, and replay tests

## Scope

Define regional simulation advancement, scheduling behavior, authoritative coordinates, system order, and reproducibility. Client render timing, network cadence, service wall-clock timestamps, and database transaction durations are separate clocks.

## Inputs and outputs

A core step takes an explicit logical `Tick`, the configured tick duration, accepted intentions in canonical order, and the current region state including seeded RNG state. It emits the next region state and ordered domain events. The runtime reports monotonic scheduling lag and queues side effects outside the core.

## Invariants

| ID | Rule |
| --- | --- |
| `C004-I01` | Advance each running region by discrete fixed steps. The core has no wall-clock, network, SQL, task, or renderer dependency. |
| `C004-I02` | Apply accepted inputs in monotonically assigned per-region ingress order within each tick after validating generation and ownership. Never derive simulation order from hash, socket, or ECS iteration order. |
| `C004-I03` | Use checked integer or fixed-point arithmetic for authoritative positions and movement. Document rounding and overflow at conversion and reject invalid coordinates before applying them. |
| `C004-I04` | Route game randomness through explicit per-region seeded state and a stable draw order. Record the rules and content revision required to reconstruct an event order. |
| `C004-I05` | Limit overdue work per scheduler poll, yield after each batch, and record delayed ticks. Overload must not inflate simulation step duration or skip already accepted logical work. |
| `C004-I06` | At each tick boundary, fence stale leases and commit owner changes first. Then apply accepted intentions and deterministic AI movement decisions, resolve navigation and movement, refresh spatial membership, resolve due combat and resulting effects, and emit public views and asynchronous persistence intents from the resulting state. |

## Limits and open decisions

Proposed foundation tuning uses 20 Hz, one 50 ms step, and signed integer coordinates in 1 cm units on the authoritative horizontal plane. The runtime initially executes at most two overdue steps in one scheduler poll. Eight overdue ticks is a proposed threshold for pausing new work and emitting overload evidence. Numeric proposals are configuration targets to validate in P12. The precise RNG algorithm, map bounds, movement tuning and recovery thresholds must be locked in their implementation phases.

## States and errors

The runtime transitions healthy → delayed → overloaded → healthy or controlled stop. When delayed, it performs only the permitted fixed steps, yields, and schedules or measures remaining debt from monotonic deadlines. At the overload threshold it pauses new admissions or rejects excess work using bounded queues. Already accepted steps retain their logical order. If the region cannot recover, it enters controlled draining under C025. Unknown tick or unsupported content revisions cannot advance a region.

## Concurrency and security

Each region has one mutation stream. Producers must cross a bounded runtime ingress boundary with a validated lease and order. Asynchronous persistence and IO completion become explicit external events and cannot race mutation inside a step. Wall-clock adjustments, client timestamps, and scheduler task ordering are outside core decisions.

## Persistence and compatibility

The persisted and replayable subset identifies logical progress, required content/rules revisions, and RNG or equivalent event inputs where needed. Restart reconciliation belongs to C018. The determinism claim covers compatible core inputs, seed, content and canonical event order. It does not extend to rendering, network arrival order, the engine as a whole, or external timing.

## Acceptance and evidence

Planned checks compare core state and emitted events for the same seeded inputs, exercise overflow and canonical ordering, and use a controllable monotonic runtime clock to show that a delayed wakeup never exceeds the configured catch-up batch or bypasses overload policy. P03 records design evidence only.

## Planned implementation and evolution

P06 introduces core time and coordinate types. P07 supplies the regional scheduler and P12 measures delay, runtime costs and overload under representative loads. See [architecture](../ARCHITECTURE.md), [identity](C003-identity-and-authority.md), and the [contract index](INDEX.md).
