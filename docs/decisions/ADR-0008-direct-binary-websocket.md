# ADR-0008 — Direct binary WebSocket and delivery classes

**Status** — Accepted for v1.0 design. Runtime evidence remains pending.

## Context

Origins needs one playable protocol on native desktop and browser
clients with bounded memory, coherent server authority and recoverable
durable outcomes. The [stack ADR](ADR-0005-origins-stack.md) selects
Axum/Tokio and independent Postcard DTOs. Region owners need a transport
boundary that isolates network delay without obscuring application ordering
or recovery.

## Decision

Use an RFC 6455 binary WebSocket over TCP with exactly one versioned
[C007](../contracts/C007-wire-protocol.md) envelope per WebSocket message.
Native and browser clients use their platform's adapter with the same
wire registry. Keep compression off. The serialized envelope is distinct
from the transport, session binding, simulation state and storage.

Keep two send classes. Nonreplaceable controls and future transaction
receipts use a bounded reliable FIFO. Full AOI snapshots occupy one
replaceable unsent mailbox. A single writer honors reliable ordering,
epoch establishment and monotonic pacing. Replacement ends when the
writer takes a message. Wire/TCP ordering applies after handoff.
[C008](../contracts/C008-transport-and-backpressure.md) owns queue
capacities, deadlines, byte budgets and the close/reconnect policy.
[C006](../contracts/C006-aoi-and-replication.md) owns view completeness.
[RFC 6455](https://www.rfc-editor.org/rfc/rfc6455.html)

## Alternatives and tradeoffs

Ordered TCP can delay later control behind earlier bytes. Closing a
stalled connection with its queues bounded is preferable for the initial
preview to silently dropping controls or acquiring an unbounded queue.
Full views simplify membership recovery and make pre-send replacement
safe within an epoch. They cost more bytes than deltas, so the
[performance budget](../PERFORMANCE-BUDGET.md) tracks real frequency,
encoded size and concentration before any compression or baseline change.
A browser may allocate a complete WebSocket message before notifying
application code. The application can check length before copying into
WASM and relies on server-side send limits and trusted endpoints for that
boundary. [WHATWG WebSockets API](https://websockets.spec.whatwg.org/)

## Consequences

A slow connection loses its lease and reconnects within the session
contract. Confirmed durable work survives through the persistence and
economy contracts. The preview does not use client-side delivery as the
commit boundary. P06 adds bounded codec fixtures, P07 verifies native
transport, P08 verifies equivalent browser participation and P12 measures
load. Consider delta snapshots, transport changes or a revised scheduling
policy only after the current profile's observed bottleneck is recorded.

## P08 delivery details

The writer measures the 100 ms minimum between snapshot write starts on
the monotonic clock. A completed flush does not restart that interval.
Both the byte bucket and the two-second starvation deadline still apply.

Session lifecycle uses the bounded WebSocket close codes below when the
socket remains writable. These are transport close values. Application
wire v1.0 envelopes and opcode assignments retain their existing bytes.

| Close code | Static reason | Effect |
| --- | --- | --- |
| 4001 | `superseded` | A newer authorized connection owns control. |
| 4002 | `credential_expired` | The current credential's lifetime ended. |
| 4003 | `detached` | The owner retired this control binding. |
| 1001 | `draining` | The local server is shutting down. |

A brief simulation catch-up retains admitted connections. The owner
completes already accepted work and returns sequenced `Busy` outcomes to
newly sampled work admitted within its bounded queues. View freshness
and transport deadlines still apply.
