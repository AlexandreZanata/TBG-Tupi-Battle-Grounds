# Origins architecture

The Origins Technical Preview runs one authoritative Rust process for one
logical world. The capital and forest each have a region owner in that
process. Linux is the presentation reference. P11 observed the same
gameplay route on native Linux and desktop Chrome WebGL2. Native Windows
execution and exact desktop presentation correspondence remain pending.
[P11 desktop evidence](evidence/P11-DESKTOP-PRESENTATION.md)

The [contract index](contracts/INDEX.md) defines authority, time, wire behavior,
persistence, client synchronization and feature-specific acceptance.
[C002](contracts/C002-architecture-and-dependencies.md) owns crate
boundaries. [ADR-0005](decisions/ADR-0005-origins-stack.md) records the
toolchain, stack and unresolved compatibility checks.

## Client and connection

```text
 Linux / Windows / browser
       |
  input bindings -> intention / local movement prediction
       |                             |
       |                      reconciliation <- bounded snapshots
       |                             |                     ^
       |                     shared Bevy view              |
       v                                                   |
  binary WebSocket adapter   <---------------->    Axum / Tokio
                                                   |
                                       bounded frame reader + codec
                                                   |
                                       session / identity validation
                                                   |
                                       explicit region routing
                                                   |
                                       bounded region-owner inbox
```

Each target runs a Bevy client with one presentation path. The native
client uses a native WebSocket adapter. The web client uses the browser's
WebSocket API when built for `wasm32-unknown-unknown`. Both carry the same
preview wire 1.2 Postcard messages. The transport accepts only bounded work,
while session state supplies identity. Client rendering and remote
interpolation run independently of simulation time. Region and session
epochs fence stale work across reconnects and transitions.

## Region ownership and time

```text
 one logical world, one server process
 +--------------------------------------------------------------------+
 | tick driver --+--> capital owner [state and spatial index]         |
 |               +--> forest owner  [state and spatial index]         |
 | region owners exchange explicit handoff messages                   |
 |                                                                    |
 | bounded input -----> fixed simulation step -----> events and views |
 |                      ^                            |                |
 |                      |                            +--> replication |
 |            admitted result values                                  |
 +--------------------------------------------------------------------+
```

The tick driver owns scheduling and supplies explicit tick inputs to
pure simulation. [C004](contracts/C004-simulation-and-time.md) defines
time step, stable ordering, integer coordinates, RNG and catch-up. Each region owner
applies admitted validated intentions, updates its state and spatial
index, and produces the results used to build views. Both regions use the same configured
fixed step and have separate regional tick counters. Socket, database and presentation work
run outside the deterministic step. Region ownership never transfers
through a client message alone. The region transfer contract governs when
a destination becomes authoritative and how stale source work is rejected.

Within a step, every living body first moves against static geometry. Then one
deterministic contact pass ([ADR-0044](decisions/ADR-0044-dynamic-body-contact.md))
resolves body-to-body contact with the catalog's anatomical capsules, a per-tick
uniform grid and a bounded kinematic solver. That pass uses its own broad phase: the
32 m spatial index that drives AOI and replication is only updated with the resolved
positions. The client runs the same solver in local prediction.

## Persistence

```text
 region owner -> bounded durable request -> repository worker
      ^                                         |
      |                                         v
 completion (ID and expected revision) <- Origins PostgreSQL
      |
 apply at a tick boundary under the owning contract
```

A repository worker persists the durable facts specified in the
persistence, transfer and reward contracts. The world receives a correlated
completion. It uses the contract's expected revision or operation identity
before resolving the pending operation. Player-facing results that require
durability are acknowledged after the transaction has committed.
Database failure may block an operation or admission as specified by its
contract. The region loop does not wait on SQL as part of a tick. Reconnect
and recovery hydrate state through the same Origins repository boundaries.
There is no Classic database connection or feature fallback.

## Workspace dependencies

```text
 P07 tbg-world-server   --> P06 tbg-world-core
                        +--> P06 tbg-world-protocol

 P08 tbg-world-client   --> P06 tbg-world-core (pure prediction)
                        +--> P06 tbg-world-protocol

 P12 tbg-world-loadtest --> P06 tbg-world-core (catalog and positions)
                        +--> P06 tbg-world-protocol
```

| Package | External boundary |
| --- | --- |
| [`tbg-world-core`](../crates/tbg-world-core/) | Integer domain values, two-region simulation, spatial grid and checked content registry |
| [`tbg-world-protocol`](../crates/tbg-world-protocol/) | Independent Serde/Postcard DTOs, bounded encoding and decoding, and historical golden fixtures |
| [`tbg-world-server`](../crates/tbg-world-server/) | Axum/Tokio loopback WebSocket, authoritative region owner and Origins PostgreSQL |
| [`tbg-world-client`](../crates/tbg-world-client/) | Bevy, native or browser WebSocket, shared views and input |
| [`tbg-world-loadtest`](../crates/tbg-world-loadtest/) | Headless client using real WebSocket connections with a shared catalog for route inputs |

The arrows indicate normal dependencies. The load client brings in the
server only for its disposable integration test. Core validates a gameplay
catalog from supplied bytes, using Serde, serde_json and sha2. Protocol uses Serde
and Postcard. The P07 server uses both through independent crates, with
bounded transport and database workers outside the fixed-step owner. It
acquires database write authority before admission and exposes operations
on its own loopback listener. The packages resolve with Rust 1.99.0 and the
[root lockfile](../Cargo.lock). See the [catalog decision](decisions/ADR-0012-foundation-catalog-format.md)
and [P07 local operation](decisions/ADR-0013-local-server-and-authority.md).
[Gameplay catalog](../content/catalog.json)

P11 demonstrates the desktop route, and P12 records the bounded local
workload. [P11 desktop evidence](evidence/P11-DESKTOP-PRESENTATION.md) · [P12 load evidence](evidence/P12-LOCAL-LOAD.md)

A future topology can place region owners in separate processes while
preserving one-world identity. That change needs a separately tested
distributed ownership and recovery design.

## Living Skies

[C029](contracts/C029-living-skies.md) owns the persistent environmental clock
and regional weather. Core computes fixed-point weather samples from
explicit time and a world seed. The server loads the climate record before
admission and refreshes regional forecasts on a separate deadline in the owner
loop. Clients extrapolate server samples independently of entity playback.
[Climate architecture](climate/ARCHITECTURE.md)
