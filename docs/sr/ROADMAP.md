# SR — Stylized Realism and Scalability

A complementary track beside [P00–P13](../ROADMAP.md) and the
[Asset Factory AF00–AF11](../assets/ROADMAP.md). Each SR phase refines a
module those tracks already own; none duplicates a system.
[ADR-0022](../decisions/ADR-0022-stylized-realism.md) records the direction.
Current state: [SR status](STATUS.md).

| Phase | Work | Owning module | Depends on | State |
| --- | --- | --- | --- | --- |
| [SR00](phases/SR00-AUDIT-AND-BASELINE.md) | Audit and baseline | AF status, Prototype 01 | — | Implemented |
| [SR01](phases/SR01-RAPTOR-ANATOMY.md) | Raptor anatomy and refinement | AF03/AF04 | SR00 | Implemented, owner review pending |
| [SR02](phases/SR02-MATERIALS-BAKING-VARIANTS.md) | Materials, baking and variants | AF05, ART-009 | SR01 | Implemented, owner choice pending |
| [SR03](phases/SR03-IDLE-WALK-ATTACK.md) | Idle, Walk and Attack | AF05 | SR01 | Implemented |
| [SR04](phases/SR04-CAMERA-AND-COMPOSITION.md) | Camera and composition | Prototype camera, C022 | Prototype 01 | Implemented on Linux |
| [SR05](phases/SR05-REFERENCE-ENVIRONMENT.md) | Modular reference environment | Prototype forest, AF registry | SR02, SR04 | Implemented on Linux |
| [SR06](phases/SR06-CHUNKS-AND-STREAMING.md) | Chunks and asset loading | Client presentation, C005 | SR05 | Groundwork (chunked ground) |
| [SR07](phases/SR07-LODS-AND-RENDERING.md) | LODs and rendering | AF08, ART-010 | SR02, SR05 | Planned |
| [SR08](phases/SR08-ANIMATION-LOD-AND-CROWDS.md) | Animation LOD and crowds | Asset instances | SR07, SR09 | Planned |
| [SR09](phases/SR09-GRAPHICS-BENCHMARK.md) | Graphics benchmark | AF09 Asset Lab | SR02 | Planned |
| [SR10](phases/SR10-MULTIPLAYER-INTEGRATION-REVIEW.md) | Multiplayer integration review | P08, P12 | SR04–SR08 | Planned |
| [SR11](phases/SR11-CONSOLIDATION-AND-ART-SIGNOFF.md) | Consolidation and art sign-off | Reviewer, owner | SR00–SR10 | Waiting for the owner |

The first delivery covers SR00–SR05. No new species are produced until
the owner chooses a raptor direction in SR11.

## Five presentation layers

Each layer has one owner and none may weaken the one above it.

| Layer | Owner | Current rule |
| --- | --- | --- |
| 1. Gameplay relevance | Server (C006) | 32 m AOI cells, enter at 48 m, exit at 56 m, threats always included |
| 2. Replication | Server transport (C007–C009) | Full AOI snapshot at 10 Hz, at most 128 rows, bounded queues |
| 3. Client visibility | Client presentation | Shows only replicated entities; camera ≤ 20 m from focus, haze ends at 125 m |
| 4. Graphic detail | Client (SR07) | LOD and visibility ranges, never removing an entity that can affect the player |
| 5. Animation rate | Client (SR08) | Lower evaluation rates far away; combat feedback at full rate |

The simulation stays at 20 Hz. No SR phase changes tick rate, message
sizes, region capacity, queues or combat rules to improve a benchmark.

## Scalability path (design only)

The process stays a modular monolith until measurements justify more. The
boundaries that must survive a split are already in the contracts:

- **One world identity** and character identity owned by persistence (C003, C015).
- **Region ownership** is explicit and fenced: a transfer writes a terminal
  receipt and a location revision; a stale owner is rejected (C017, C018).
- A future **connection gateway** terminates sessions and forwards
  intentions to the owning **regional worker**; the seat still comes from
  the connection (C003).
- **Admission control** and per-region concentration limits protect a
  crowded region independently of total world capacity (C024).
- **Recovery** restarts a worker from the last durable checkpoint and
  re-fences ownership (C018).

Microservices, Redis, Kubernetes, QUIC and cross-machine distribution are
out of scope until a measured need and an owner authorization exist. Total
world capacity and the capacity of one crowded region are measured and
reported separately (P12, SR10). No claim of 1,000, 5,000 or 10,000
players is made without matching evidence.

## Graphics profiles

Low, Medium and High profiles may later scale shadows, draw distance,
vegetation density and LOD distances. A profile is identical on Linux,
Windows and desktop web, affects presentation only, and never changes
attack range, threat visibility or any competitive information. No
profile ships until the [desktop correspondence contract](../ui/DESKTOP-UI-CONTRACT.md)
covers it.
