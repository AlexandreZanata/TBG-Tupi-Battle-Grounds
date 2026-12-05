# Proposal: delta-encoded snapshots (owner decision needed)

Status: **approved by the owner on 2026-12-05 and implemented as
[ADR-0048](../decisions/ADR-0048-delta-snapshots.md)** (wire 1.21). The
measured result is in the [delta snapshot
evidence](evidence/DELTA-SNAPSHOTS-2026-12-05.md); this page keeps the original
proposal and its estimates. The implementation adds motion prediction, which
the estimate below did not count.

## Problem

Each client receives a full AOI snapshot every second tick (10 Hz). In the
crowded four-region bench ([crowds and full
worlds](evidence/CROWDS-AND-SERVER-2026-12-05.md), 256 players), snapshots
average 1,381 B (at most 81 rows). That is 13.5 KiB/s per client crowded and
5.1 KiB/s spread. These figures already meet C024's 32 KiB/s per client.

The cost is server egress. 256 crowded players send about 3.4 MiB/s (about
28 Mbit/s), around 8.9 TB per month at sustained full load. A full world
reaches the VPS's transfer allowance and uplink long before the CPU, which
the projection work left at a 3.84 ms owner-thread p99.

Most of each row does not change between two snapshots:
- identity, content reference, maximum HP, level, appearance, standing and
  PvP flags change only on events;
- a moving entity changes its position by a few tens of centimeters and
  sometimes its facing;
- an idle entity changes nothing.

## Design

The standard technique of action games with authoritative servers: send each
snapshot as a delta against the previous one the connection actually wrote.
Quake 3 and Source deltas against the last acknowledged snapshot. Overwatch
and Valorant do the same with acknowledged baselines.

- **Baseline.** The previous snapshot written on the same WebSocket. TCP
  delivers in order and a lost connection is a new connection, so this
  needs no acknowledgments.
- **Keyframe.** A full snapshot on a fresh connection driver, after a
  region change or an epoch change (hot-edge resume and cutover), and
  whenever the delta would be larger than the full frame.
- **Delta row.** The row's position in the previous snapshot, a field mask,
  then only the changed fields. Positions are written as zigzag-varint
  differences.
  - An unchanged row is one bit in a presence mask.
  - Entities that entered the view are full rows.
  - Entities that left are implied by their absence.
- **Opt-in.** A client capability flag in Hello (a reserved header bit) and
  a new snapshot opcode. Older clients keep receiving full snapshots, so the
  rollout needs no forced update.
- **Where.** Encoding runs on the connection tasks, where full encoding runs
  today, against that connection's last frame. The owner thread and the
  shared projection pass stay as they are. Decoding goes in the client
  transport inbox and in the load-test bots.

## Expected effect (estimate, to be measured)

A full row is about 17 B on average. The estimate per delta row:
- a moving entity: about 5–6 B (reference, mask, two 1-byte position
  differences, sometimes facing);
- an idle entity: under 1 B.

With most rows moving, as in the crowded bench, that is roughly a 60–70 %
cut: about 13.5 → 4–5 KiB/s per client crowded and 28 → 9–11 Mbit/s for 256
players. These are estimates from the row layout, not measurements.

## Proof and validation before shipping

- **Round trip.** For every view of the capacity bench's deterministic
  worlds, crowded and spread, decoding the delta against the previous view
  must give back exactly the full snapshot. The bench is
  `cargo test --release -p tbg-world-server --lib capacity -- --ignored --nocapture`.
- **Bytes.** Bytes per client from the same bench, full and delta, for both
  worlds.
- **Live check.** The 25-bot crowd lab and the loadtest scenario, with bots
  decoding deltas, checked against keyframes.
- **Compatibility.** An old client against a new server, and a hot-edge
  resume in the middle of a delta stream.

## Files it would touch

- `crates/tbg-world-protocol`: the delta module, the opcode, the Hello
  flag and VERSION_MINOR.
- `crates/tbg-world-server/src/transport/active`: the per-connection
  baseline.
- `crates/tbg-world-client/src/game/transport`: the inbox decoder.
- `crates/tbg-world-loadtest/src/wire.rs`: the bots' decoder.
- Contract docs: C007/C008 wire and C024 measurement.
