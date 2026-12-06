# C008 — Transport and backpressure

**ID** — `C008`

**Version** — 0.1.0

**Status** — Partially implemented. P07 delivers bounded local binary WebSocket transport and reliable control delivery. Kernel stall and load measurements remain pending.

**Owner** — Origins server transport maintainers.

**Consumers** — Admission, region owners, protocol codecs, clients and operations.

## Scope

Move one [C007](C007-wire-protocol.md) binary envelope per RFC 6455
WebSocket message over TCP. The native and browser adapters carry the
same ordered application protocol. This contract owns transport bounds,
queue scheduling and connection failure policy. It references session
identity, world time, replication and durable operations. UDP, QUIC,
WebTransport, other transports and WebSocket compression are outside the
initial profile. Delta views exist from wire 1.21 (ADR-0048).

## Inputs and outputs

The receive adapter takes complete bounded WebSocket messages and produces
validated envelopes, bounded pending inputs or a typed transport failure.
It checks native frame and reassembled message limits before application
decode. WebSocket message framing may fragment one bounded message, but
an Origins envelope never spans multiple WebSocket messages. WebSocket
Ping/Pong/Close control retains RFC 6455 bounds. The Origins Ping/Pong
messages belong to the application, so the browser can echo a nonce
without relying on the browser exposing protocol-level pings.
[RFC 6455 data and control frames](https://www.rfc-editor.org/rfc/rfc6455.html#section-5)

The write adapter takes a reliable FIFO, a replaceable full-view mailbox
and a separate replaceable climate mailbox per active connection. Handshake and region control,
`IntentResult`, errors, heartbeat and any future nonreplaceable notice
use the FIFO. Complete `Snapshot` and `ClimateSync` samples use their respective mailboxes. A single
writer owns serialization, transport send and flush. From 1.21 it serializes
the selected view as a delta from the last view it wrote on that connection
(ADR-0048), so coalescing still drops whole unsent views and never a delta.

## Invariants

| Stable ID | Requirement |
| --- | --- |
| `C008-I01` | Set finite native frame, message, read and write bounds before accepting application data. Require binary messages with exact C007 validation. Decline compression extension offers without rejecting an otherwise valid upgrade. Reject text messages, malformed fragmentation, oversized messages and compressed or reserved-bit frames outside the negotiated profile. |
| `C008-I02` | Replace only the unsent snapshot or climate sample held in its mailbox. A writer-held message and bytes handed to the adapter, OS or TCP cannot be replaced or retracted by a newer sample. |
| `C008-I03` | Handshake, region and terminal controls, and future transaction notices remain reliable and in FIFO production order. Freeing a slot for a snapshot removes no reliable item. On saturation, reject work before admission or disconnect a stalled connection rather than dropping a required control from an open session. |
| `C008-I04` | The writer prioritizes ready reliable control. A new epoch changes the sender's eligible view and climate sample only after its `RegionBegin` is sent in the same ordered stream. Skip unsent data for obsolete epochs. |
| `C008-I05` | Socket or database delay never blocks an authoritative tick. Enqueue uses bounded nonblocking capacity or a typed failure. Revalidate the current lease and owner when taking inputs for application. |
| `C008-I06` | Limit pending work and paced encoded bytes per connection. Scheduler catch-up cannot release a backlog of stale snapshots or manufacture additional wall-clock send capacity. |
| `C008-I07` | A transport close releases only the closing lease's local resources. Durable outcomes remain authoritative and are recovered under the owning contracts through a current session. |
| `C008-I08` | Record replacement, queue pressure, bytes, rates and termination with bounded reason labels. Never include credentials, raw message bodies or identifiers as metric labels. |

## Limits and open decisions

The following are proposed per-connection defaults. Application bytes
include the C007 header and exclude TLS, TCP and WebSocket framing.

| Limit | Proposed value and enforcement |
| --- | --- |
| Native receive maximum | Server frame and aggregate message at most 512 B. Native client frame and aggregate message at most 9,216 B, with the stricter 1,024 B application limit for server non-snapshot controls. Native adapters apply receive caps before reassembly can exceed the message budget. |
| Native WebSocket buffers | Read buffer 4 KiB, eager write target 0 B and 16 KiB maximum library write buffer, configured explicitly rather than using library defaults. Stop on buffer-full or partial-write failure. Confirm actual allocations in P07/P08. |
| Inbound application queue | At most 8 pending sequenced messages per active connection and one bounded candidate undergoing decode. At most 2 admitted requests reach application per connection per simulation tick. Eight 512 B slots cap queued encoded equivalents at 4 KiB, and the current decoder candidate adds at most 512 B. |
| Inbound wall-clock rate | Token bucket refilled at 30 application messages/s with a burst of 40, including application heartbeats and resync after admission. Under the message ceiling this is at most 15 KiB/s sustained and a 20 KiB initial burst. One matching response per outstanding heartbeat and at most one resync/s. Check capacity and rate before queuing further sequenced work. |
| Reliable write queue | 16 slots of no more than 1 KiB each. Reservations for pending reliable results count against the 16-slot limit. Reserve 4 slots for connection/region control and closure handling. Routine intent replies cannot consume those slots. A resync reserves a result slot and a region-control slot before admission. |
| Reliable send rate | 32 KiB/s encoded application bytes on monotonic refill, burst at most 16 KiB. Wait only within the close deadline if the FIFO head is temporarily rate-limited. Capacity is reserved before accepting work that needs a terminal control. A FIFO head that remains unable to send for 2 s closes the connection. At 30 incoming requests/s even worst-case 1 KiB terminal results consume only 30 KiB/s, leaving headroom in v1.0 where results are small. |
| Full snapshot send rate | One replaceable unsent snapshot up to 9 KiB per connection. Pace sends at least 100 ms apart on monotonic time and use a 90 KiB/s encoded-byte bucket with a one-snapshot burst. A healthy nominal 10 Hz stream of largest snapshots uses 90 KiB/s, plus reliable controls and framing. Tick catch-up cannot replenish this bucket or waive the interval. Close if a ready epoch cannot send a view for 2 s despite continued opportunities. Replacing the pending view or exchanging heartbeats does not reset that starvation timer. |
| Climate send rate | One replaceable unsent sample up to 122 B per connection. The existing control byte budget and write deadline apply. The region barrier and increasing revision gate eligibility. |
| Outbound application memory | 16 KiB queued reliable payload + 9 KiB pending view + 122 B pending climate sample + one writer-held message up to 9 KiB. Total application staging also includes up to 4.5 KiB inbound application payload. This excludes per-slot metadata, parsed values, allocator overhead, adapter buffers and OS/TLS/network buffers. C024 requires separate measurements. |
| Handshake, idle, send and heartbeat | At most 5 s from upgrade until handshake completion. Close an active connection after 30 s of no valid application activity. A ready queued write plus send and flush has a 2 s deadline from its blocked/selected point. Challenge with an application heartbeat every 10 s when there is no outstanding nonce. Start the proposed 10 s response deadline at actual application Ping send and flush. Close without a matching Pong by that deadline independently of other valid traffic. A mismatched nonce or malformed payload cannot extend liveness. |

The native adapter controls can be located before the application using
Axum's frame, message and buffer settings. The browser WebSocket API
does not let application code prevent the browser from allocating an
incoming complete message. On browser receipt, check the binary
`ArrayBuffer` length before copying into WASM memory or decoding.
Browser upload checks `bufferedAmount` before `send` and stops sending if
the projected queued application bytes would exceed 4 KiB. Continued
backpressure triggers local closing after the write deadline. Browser
buffer metrics do not include framing or OS/network queues. The server
must enforce outgoing bounds independently of either client's behavior.
[Axum WebSocket adapter](https://raw.githubusercontent.com/tokio-rs/axum/axum-v0.8.9/axum/src/extract/ws.rs) · [WHATWG WebSockets API](https://websockets.spec.whatwg.org/)

## States and errors

Upgrade → awaiting hello → active → draining or closing → closed. Apply
the handshake deadline to pre-active work. During shutdown stop new
admission and follow C025 for pending durable operations. During regular
operation, malformed, stale-session or flooded traffic follows C007 and
C023. A ready request that has no pending input or reliable receipt
capacity receives `Busy` only if it can be resolved in order within the
remaining budget. Otherwise close before admitting it. Do not skip points
in the C007 terminal sequence to send an out-of-order `Busy` receipt.
If the message rate budget is exhausted, refuse further work and close
with a bounded `RateLimited` reason when delivery is feasible. On write
timeout, queue saturation that prevents required controls, sustained view
starvation, or socket failure, invalidate this connection's lease and release its
mailbox and reservations. Try a bounded close frame when available.
Drop the transport when graceful closure cannot finish on time.

## Concurrency and security

Reserve inbound and reliable response capacity before admitting a
sequenced request. Reserve the `RegionBegin` barrier before authorizing
a view epoch change on the live connection. If a committed transfer
cannot be reported, fence the connection and recover its durable
route on reconnect. A region owner resolves admitted inputs and publishes
results in order without awaiting a writer. Reservations account for
payload capacity but do not place empty items ahead of ready controls.
The writer serializes one message at a time and includes send and flush in
its deadline. A completed source snapshot already handed to TCP may
arrive before a subsequent `RegionBegin`. After that boundary, only
the established epoch's views may be transmitted. Readers, writers,
router and persistence workers retain no unbounded spill queue. The
server uses a monotonic clock for pacing, age and deadline decisions.
Browser activity or client timestamps never determine authoritative time.

## Persistence and compatibility

Queue items and heartbeat state belong to a connection and disappear
at its end. If a commit succeeds while a writer fails, a reconnect
reloads the durable outcome under C015 and C016. Failure to observe a
receipt is not evidence that a transaction ran or rolled back. The 1.21
delta protocol (ADR-0048) meets the conditions this contract set for one:
its baseline is the frame the single writer last wrote on an ordered
reliable stream, which a lost frame would have closed, so the transport
acknowledges it; resync is explicit, since every `RegionBegin` drops the
baseline at both ends and the next snapshot is full; and the queue rules are
unchanged, because the mailbox still holds complete views. A new connection
or connection driver starts with a full snapshot.

## Acceptance and evidence

P08 verifies bounded real multiplayer progress during a brief peer read pause, snapshot pacing and coalescing, and lifecycle close reasons. Kernel saturation and capacity remain pending.
See [P08 evidence](../evidence/P08-MULTIPLAYER.md).

P07 exercised binary handshake and movement over WebSocket and rejected
malformed, oversized and incompatible messages. The server uses bounded
reliable queues and one replaceable complete view per session. [P07 server evidence](../evidence/P07-AUTHORITATIVE-SERVER.md).

Kernel-buffer stall and saturation tests, transition ordering, and
verification of all deadlines with a controllable clock remain pending.
P08 exercises browser handling and reconnect. P12 measures bytes, memory
high-water marks, coalescing, timeouts and per-connection overhead.

## Planned implementation and evolution

P07 implements the reader, writer and mailbox boundaries in the server.
P08 implements client adapters and validates session/epoch interactions.
P12 measures limits and capacity. More complex send classes, adaptive
replication or a separate transport require evidence that the single
profile creates a material constraint. See
[ADR-0008](../decisions/ADR-0008-direct-binary-websocket.md).
