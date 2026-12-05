# ADR-0048: Delta snapshots on the ordered stream

- **Status:** Accepted. The owner approved the [delta snapshot proposal](../perf/SNAPSHOT-DELTA-PROPOSAL.md)
  on 2026-12-05 ("vamos implementar isso da maneira mais otimizada possível, sem perder qualidade").
  Nothing is deployed.
- **Date:** 2026-12-05
- **Extends:** C006 (AOI and replication), C007 (wire protocol), C008 (transport), C024 (capacity).
  Wire 1.20 → 1.21. No server migration, no catalog change, no rule change.
- **Evidence:** [Delta snapshots](../perf/evidence/DELTA-SNAPSHOTS-2026-12-05.md).

## Context

Every client receives a complete AOI view at 10 Hz. With 256 players in the crowded four-region
bench a view averages 1,379 B (81 rows at most): 13.5 KiB/s per client, about 28 Mbit/s for the
server. A full world reaches the VPS uplink and transfer allowance long before its CPU. Most of a
row repeats from one view to the next: identity, content, maximum HP, level, look and standing
change only on events, and a walking entity moves along a line.

## Decision

1. **Baseline: the last snapshot written on the same stream.** A WebSocket delivers frames in
   order, and a frame that cannot be delivered ends the connection. The writer is the only
   producer of the stream, so the frame it last wrote is the frame the peer last read: the
   ordered reliable transport acknowledges it, and no acknowledgment message is needed. A hot-edge
   resume hands the client to a new connection driver, which starts without a baseline.
2. **Keyframes.** A snapshot is written whole (opcode `0x83`, unchanged) on a new connection
   driver (a new connection or a hot-edge resume), after a `RegionBegin` (transfer, teleport and
   resync establish their epoch with one), when the view's epoch differs from the baseline's, and
   when a delta would
   exceed the snapshot frame limit. Both ends forget the baseline at a `RegionBegin`: the writer
   once it has written it, the reader once it has read it.
3. **Delta frame (opcode `0x94`).** A header of differences from the baseline (wrapping, so every
   value is representable) and the low byte of the baseline's view sequence, which a reader
   holding another baseline refuses (`StaleView`). Rows are matched by entity lifetime through a
   merge of the two ID-ordered lists: the rows that left are a set over the baseline's rows, the
   rows that changed a set over the kept rows, then each changed row's field mask and fields, then
   the rows that entered, whole. The rebuilt rows are merged by ID, so the result is the same
   complete, ordered view the full frame carries, and it passes the same validation.
4. **Row sets take their shortest form.** A count, then member gaps, non-member gaps or a bitmap,
   whichever is shortest; the count and the view size decide it, so there is one encoding.
5. **Motion prediction.** Both ends keep each row's movement between the two last snapshots and
   expect it to continue, scaled by the tick interval. Positions are written as the difference
   from that prediction, and a row that moved as predicted and changed nothing else costs one bit.
   The prediction is integer arithmetic on values both ends hold, so they agree exactly. A full
   snapshot resets every motion to zero.
6. **Canonical form.** Each view has one delta encoding against a baseline: a flagged field must
   change, a changed row must flag something, and a row set must take its shortest form. Anything
   else is `NonCanonical`.
7. **One version.** Server and client must match the wire version exactly, so 1.21 has no
   negotiation and no opt-in flag: every 1.21 connection uses deltas.

## Consequences

- In the capacity bench, every one of 124,614 views decoded back to exactly its full snapshot.
  Deltas average 67 B against 1,379 B in the crowded world (4.9 %, 0.7 KiB/s per client) and 28 B
  against 520 B spread (5.5 %). Without motion prediction they would be 12.3 % and 14.3 %.
- Encoding a delta takes about 2 µs per view, less than a full encode. The writer no longer clones
  each view to encode it. The server keeps one previous view per connection, which it already
  shared as an `Arc`.
- Clients render exactly what they rendered before: the decoded snapshot is bit-identical to the
  full one, and nothing after decoding changed.
- A reader must pass every server frame through one `ServerDecoder`, including snapshots it then
  drops. `decode_server` alone refuses a delta (`UnexpectedMessage`).

## Rejected

- **Acknowledged baselines (Quake 3, Source, Overwatch).** They exist for unreliable datagrams.
  Over TCP the written frame is already acknowledged by the ordering.
- **WebSocket per-message compression.** Generic compression costs CPU per connection and still
  sends unchanged rows. The delta sends none.
- **Field quantization or bit packing.** Gains a few bytes more per changed row at the cost of
  precision or a bit reader; the remaining 67 B average does not justify it.

## Reopen if

Snapshots move to an unordered or unreliable transport (UDP, WebTransport datagrams), the writer
stops being the only producer of its stream, or rows gain fields large enough to need their own
delta rules.
