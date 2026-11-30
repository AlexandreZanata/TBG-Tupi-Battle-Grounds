# C002 — Architecture and dependencies

**ID** — `C002`

**Version** — 0.1.0

**Status** — Accepted. Dependency graph and runtime evidence are pending.

**Owner** — Origins architecture maintainer.

**Consumers** — Core, protocol, server, client, load-test and build maintainers.

## Scope

Define Rust crate ownership, permitted dependency direction and the first
runtime topology. [ADR-0005](../decisions/ADR-0005-origins-stack.md) records
the version pins and stack decision. Deployment, distributed transfer,
delivery automation, protocol fields and player-visible behavior have their
own [contracts](INDEX.md).

## Inputs and outputs

| Crate | Inputs | Outputs | Permitted direct Origins dependencies |
| --- | --- | --- | --- |
| `tbg-world-core` | Validated content values, explicit tick, seed and ordered domain intentions | Authoritative state changes, simulation events and immutable world queries | None |
| `tbg-world-protocol` | Bounded bytes or versioned wire DTOs | Validated DTOs or typed decode failures, encoded messages | None |
| `tbg-world-server` | Connections, decoded intentions, content, tick scheduling and persistence completions | Routed intentions, replication messages, durable operations and operator signals | Core, protocol |
| `tbg-world-client` | Device input and accepted wire updates | Client intentions, view state and Bevy presentation | Core, protocol |
| `tbg-world-loadtest` | Bounded scenario configuration, credentials supplied through authorized fixtures, wire updates | Real protocol traffic and measured run results | Protocol |

The client may reuse pure movement rules for local prediction. The
protocol declares wire DTOs independently so storage shape, domain
internals and runtime types cannot become implicit wire fields. The server
and client explicitly map between domain and wire values.

## Invariants

| ID | Requirement |
| --- | --- |
| `C002-I01` | Workspace members are explicit and `legacy/` is excluded. No Origins package, asset, service, runtime configuration, database or deployment path depends on Classic. |
| `C002-I02` | Core has no I/O, SQL, sockets, wall clock, async runtime, platform handle or rendering dependency. It advances from explicit ticks and values. |
| `C002-I03` | The protocol has no game engine, socket, server, database or platform dependency. Transport adapters consume its messages. |
| `C002-I04` | The server is headless. Its dependency closure excludes Bevy, audio, windowing and rendering. Client-only platform adapters stay in the client and the load generator stays headless. |
| `C002-I05` | One Origins process hosts one logical world and the two initial regions. Each region has one logical owner at a time. |
| `C002-I06` | A region owner is the only writer of its authoritative state. Networking and persistence can submit bounded requests or result values. They do not hold mutable region state or block an authoritative tick on socket or SQL I/O. |
| `C002-I07` | The client sends intentions. Local prediction and presentation cannot commit character state, combat, inventory, rewards, durable writes or outcomes. |
| `C002-I08` | The load-test client exercises the real protocol and never calls internal server methods or writes the database directly. |

## Limits and open decisions

The first topology is a modular monolith with two region owners. The
physical task or worker partition is an implementation choice that must
preserve the fixed update order in [C004](C004-simulation-and-time.md). Mailbox,
connection, entity and database limits and admission policies belong to the
owning [contracts](INDEX.md). An extra message bus, second protocol stack,
standalone region process or external coordinator requires a later decision
with evidence.

## States and errors

Boot validates the versioned content and exclusive runtime configuration
before admission. Invalid configuration, incompatible durable schema or
failure to establish required persistence keeps admission closed.
The normal lifecycle is booting, accepting, draining, stopped.
During running operation, transport rejections stay outside the simulation
and durable operations remain unconfirmed on repository error. The owning
network, persistence and delivery contracts define retry and drain
transitions.

## Concurrency and security

The session layer binds a validated intention to its authenticated identity
and generation under [C003](C003-identity-and-authority.md). A region
applies admitted work at deterministic tick boundaries. Cross-region
routing hands off ownership through the transfer contract. PostgreSQL work is performed independently from the region tick,
with bounded admission and completions correlated to the original request.
The render and network schedules are independent. Connection and runtime
configuration values are kept out of core and protocol.

## Persistence and compatibility

The initial SQL repository uses its own Origins PostgreSQL database,
role and migration history. Application schemas, core state and wire
messages evolve independently. Reject incompatible schema or protocol
versions at the corresponding boundary and keep migration, protocol and
content compatibility checks separate. Release artifact names, state paths
and credentials remain separately scoped from Classic.

## Acceptance and evidence

In P06, inspect the resolved lockfile, metadata and dependency tree for each
existing package and relevant target. Confirm `C002-I01` through
`C002-I04`, including no Classic dependency and no engine in core/protocol.
In P07 and later phases, check the server graph and test two region owners,
bounded mailboxes and tick progress under deliberately stalled I/O
(`C002-I05` through `C002-I07`). P12 checks that only real sessions and
protocol messages create load (`C002-I08`). Architecture and upstream
manifest review are P03 evidence. No lockfile, build, runtime or capacity
test is claimed by P03.

## Planned implementation and evolution

P06 adds core and protocol. P07 adds the server. P08 adds the client.
P12 adds the load-test client. A future deployment can partition region
owners across processes while preserving one logical world. A real
distributed handoff must first prove ownership fencing, failure recovery and
interoperability.
