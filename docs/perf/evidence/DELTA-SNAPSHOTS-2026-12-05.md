# Delta snapshots: measured (2026-12-05)

[ADR-0048](../../decisions/ADR-0048-delta-snapshots.md), wire 1.21. The owner approved the
[proposal](../SNAPSHOT-DELTA-PROPOSAL.md) on 2026-12-05 and asked for it "in the most optimized way,
without losing quality".

## Quality

A delta changes the bytes of a snapshot, not the snapshot. Each one is decoded against the
reader's baseline into the complete view the server produced, and that view goes through the same
validation as a full frame. Nothing the client does after decoding changed, so every client
renders exactly what it rendered before.

- **Capacity bench:** each delta was decoded and compared with its full view: 77,056 crowded and
  47,558 spread, every one identical.
- **Unit tests:** a 600-view stream with walking, turning, fighting, entering, leaving and reused
  IDs, rebuilt exactly. Region begins and new writers start whole. A reader holding another
  baseline refuses the frame. 4,000 corrupted frames are refused or still valid, never a panic.
- **Contract:** a baseline and two deltas derived by hand from the format, byte for byte against
  the encoder ([fixtures](../../../crates/tbg-world-protocol/tests/fixtures/v1_21.hex)).

## Bytes: capacity bench

`cargo test --release -p tbg-world-server --lib capacity -- --ignored --nocapture`. The four Origins
regions are full (256 players crowded, 158 spread), 600 ticks. Each player holds a heading for 40
ticks, then turns.

| World | Full snapshot | Delta | Delta without prediction | Per client, full → delta |
|---|---|---|---|---|
| Crowded, 256 players | 1,379 B avg, 1,561 B max | 67 B avg (4.9 %) | 169 B (12.3 %) | 13.5 → 0.7 KiB/s |
| Spread, 158 players | 520 B avg, 1,057 B max | 28 B avg (5.5 %) | 74 B (14.3 %) | 5.1 → 0.3 KiB/s |

For the crowded world, server egress drops from about 28 Mbit/s to about 1.4 Mbit/s. The largest
delta (1,490 B) is a view whose rows almost all entered, which costs about what a full frame
costs.

Encoding a delta takes 2 µs at p50 and 5 µs at p95 per view. The full path took about 9.6 µs per
view, including the copy of the view it no longer makes. The owner thread is unchanged: encoding
runs on each connection's task.

The bench's straight walks favour the prediction. Without it, deltas are still 12–14 % of full;
real movement falls between the two. The 25-bot live check below measures real bots.

## Live check

1.21 server, 25 load-test bots and the 1.21 client in the GPU lab. Explorer City, NVIDIA High,
concentrated scenario. Each bot decodes every frame with `ServerDecoder` and checks each view
with `ClientView`. It also re-encodes each decoded view as a full frame, to count what 1.20 would
have sent.

| Run | Bots admitted | Protocol failures | Snapshots | As received (deltas) | As full frames | Share |
|---|---|---|---|---|---|---|
| 60 s | 25 | 0 | 13,795 | 617,907 B | 8,895,161 B | 6.9 % |

Per bot that is about 410 B/s of snapshots instead of 5.8 KiB/s. The steady-state downstream for
all messages is 494 B/s at p50 and 538 B/s at p99, against C024's 32 KiB/s target. The client
played the whole run on the delta stream, with no protocol close.

A second, 50 s run ended while the bots were still in view: the client showed the crowd (11,883
entities, 24 players nearby on the HUD, riders on their raptors with nameplates) at 77.7 FPS mean.
Its still frame stays in the lab output, not in git; no full-snapshot still was taken to set
beside it, since the decoded views are identical by construction and by test.

## Checks

- `cargo test --release -p tbg-world-protocol`: unit, contract and inherited wire tests passed.
- `cargo test --release -p tbg-world-server --lib transport`: 12 passed.
- `cargo test --release -p tbg-world-client --lib -- game::transport`: 7 passed.
- Release builds: `tbg-world-server`, `tbg-world-loadtest`, `tbg-world-client` and the
  `live_vps_multiplayer` example. The only warning is the vendored wgpu-core lint warning that was
  already there.
- Capacity bench and the two live runs, as above.

## Not verified

- Windows and desktop web. The decoder is shared Rust code in the client transport, but no
  Windows or browser session has read a delta stream yet. The web phase is deferred.
- A hot-edge cutover with a live delta stream. The unit test covers a new writer on the same
  stream.
