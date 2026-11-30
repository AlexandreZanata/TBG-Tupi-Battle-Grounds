# Origins architecture

Origins is planned as one authoritative Rust process for one logical world.
The initial capital and forest each have an explicit region owner in that
process. Linux is the presentation reference. The same gameplay-facing
presentation targets native Windows and desktop browsers. The
[contract index](contracts/INDEX.md) defines authority, time, wire behavior,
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
versioned Postcard messages. The transport accepts only bounded work,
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

## Dependencies and delivery sequence

```text
 P07 tbg-world-server   --> P06 tbg-world-core
                        +--> P06 tbg-world-protocol

 P08 tbg-world-client   --> P06 tbg-world-core (pure prediction)
                        +--> P06 tbg-world-protocol

 P12 tbg-world-loadtest --> P06 tbg-world-protocol
```

| Package | External boundary |
| --- | --- |
| `tbg-world-core` | Integer domain values and explicit simulation inputs |
| `tbg-world-protocol` | Serde/Postcard versioned DTOs, bounded decoding |
| `tbg-world-server` | Axum/Tokio, native networking and Origins PostgreSQL |
| `tbg-world-client` | Bevy, native or browser WebSocket, shared views and input |
| `tbg-world-loadtest` | Headless native client that uses the protocol over real connections |

Read the arrows as «depends on». P06 begins with only core and protocol.
The other packages enter when their owning phase has a real implementation.
The server uses neither Bevy nor an isolated ECS crate in the foundation.
The next topology, if measurements warrant it, can place region owners in
separate processes. The boundary keeps the same one-world identity model.
That change still needs a separately tested distributed ownership and
recovery design.
