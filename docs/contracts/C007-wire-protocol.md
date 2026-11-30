# C007 — Wire protocol

**ID** — `C007`

**Version** — 0.1.0

**Status** — Accepted design for wire v1.0. Numerical bounds are proposed until P06 and P07 supply codec and transport evidence.

**Owner** — Origins protocol maintainers.

**Consumers** — Server admission and region owners, client transports and synchronization, and load-test clients.

## Scope

Define the protocol between one client session and the Origins server. The
wire DTOs carry values, intentions and authoritative results separately from
the WebSocket adapter, core state and durable storage. See
[C003](C003-identity-and-authority.md) for identity,
[C006](C006-aoi-and-replication.md) for public membership and
[C008](C008-transport-and-backpressure.md) for transport behavior. Deltas,
compressed messages, public account login and cross-version negotiation
are future work.

## Inputs and outputs

One binary WebSocket message carries one complete application envelope.
Offset 0 through 3 is ASCII `TBGO` (hex `54 42 47 4f`). Offsets 4 through 7
are one byte each for major version, minor version, opcode and reserved
flags. In v1.0 the first two bytes after the magic are `1` and `0`, and the
reserved flags byte is `0`. The remainder is the opcode's Postcard body,
without another transport length prefix or COBS framing. Its exact field
order is given below. Fixed-width Rust types identify the data model.
Postcard encodes multi-byte integers as varints and signed multi-byte
integers using ZigZag. No wire field uses `usize`, native memory layout or
host byte order. [Postcard wire specification](https://postcard.jamesmunns.com/wire-format.html)

`WorldId`, `RegionId`, `CharacterId`, `EntityId`, `EntityGeneration`,
`SessionGeneration` and `RegionEpoch` use nonzero `u64` wire values with
separate domain meanings. `Tick`, `ClientSeq` and `viewSeq` use `u64`.
Sequence and tick values stay in Rust on WebAssembly. A
`CatalogDigest` is the exact validated catalog SHA-256 described by
[C014](C014-content-and-assets.md), encoded as 32 raw bytes. A
development credential is also 32 raw bytes and has no domain ID or
client-supplied expiry embedded in it.

| `ClientMsg` opcode | Body in order | Use |
| --- | --- | --- |
| `0x01 Hello` | `catalogDigest: [u8; 32]`, `devCredential: [u8; 32]` | First application message, once after the upgrade. v1.0 uses the development credential defined by C010. |
| `0x02 Intent` | `clientSeq: u64`, `regionEpoch: u64`, `intentKind: u8`, kind-specific fields | After `Welcome`. The current connection supplies character and lease. |
| `0x03 Resync` | `clientSeq: u64`, `knownRegionEpoch: u64`, `knownViewSeq: u64` | Request a new baseline. Zero means that the sender has not established the relevant epoch or view. This is a request, not a claim about server state. |
| `0x04 Pong` | `nonce: u64` | Echo the one outstanding server application heartbeat. |

| `Intent` kind | Fields after `intentKind` | Use |
| --- | --- | --- |
| `0x01 Move` | `dirX: i8`, `dirZ: i8` | Set desired direction using axis samples in `-1..=1`, where zero is neutral. Movement is integrated once at the server tick, including when multiple settings receive terminal results in the same tick. |
| `0x02 AttackTarget` | `entityId: u64`, `entityGeneration: u64` | Name a previously visible target in the current established region view. The server owns validation and the result under C012. Reject with `UnsupportedIntent` before that gameplay enters the preview. |

| `ServerMsg` opcode | Body in order | Use |
| --- | --- | --- |
| `0x81 Welcome` | `sessionGeneration: u64`, `worldId: u64`, `characterId: u64` | An admitted authenticated session bound to the transport. |
| `0x82 RegionBegin` | `regionEpoch: u64`, `regionId: u64`, `selfEntityId: u64`, `selfEntityGeneration: u64`, `beginTick: u64` | Ordered reliable control establishes a new region view and the local entity handle. |
| `0x83 Snapshot` | `regionEpoch: u64`, `viewSeq: u64`, `serverTick: u64`, `lastAppliedMoveSeq: u64`, `lastResolvedClientSeq: u64`, `rowCount: u16`, then exactly that many `EntityRow` values | Complete public membership of one region projection at the recorded tick. The self row is the authoritative reconciliation base. |
| `0x84 IntentResult` | `clientSeq: u64`, `resultCode: u8` | Terminal resolution for one admitted, sequenced intent or resync. |
| `0x85 Ping` | `nonce: u64` | Server application heartbeat challenge and RTT sample. |
| `0x86 ProtocolError` | `errorCode: u8` | Bounded reason when the server can use the known wire version and the transport can still send safely. Fatal protocol outcomes close the connection. |

An `EntityRow` contains `entityId: u64`, `entityGeneration: u64`,
`contentRef: u16`, `xCm: i32`, `zCm: i32`, `facing: u8`, in that order.
The session and `RegionBegin` supply world and region. The nonzero
`contentRef` is the one-based ordinal of a public mount or creature
definition. Sort first by the ASCII kind name (`creature` or `mount`),
then by its ASCII stable key. Both peers use the admitted digest for
that mapping, reject unknown ordinals, and keep durable content keys
separate. Position units conform to
[C004](C004-simulation-and-time.md). Facing uses clockwise eighth-turn
steps, with 0 toward positive Z and 2 toward positive X. Richer public
appearance or combat fields require a reviewed schema change.

Stable result codes are `0 Accepted`, `1 InvalidIntent`, `2 StaleView`,
`3 UnknownTarget`, `4 UnsupportedIntent`, `5 Busy` and
`6 RuleRejected`. Stable protocol error codes are `1 Malformed`,
`2 UnsupportedVersion`, `3 CatalogMismatch`, `4 AdmissionDenied`,
`5 SequenceViolation`, `6 RateLimited` and `7 Unavailable`.
Additional values are reserved. Use explicit numeric discriminants and
DTO field order in the codec. Declaration order of Rust enums is not the
opcode registry. Economic receipts and future nonreplaceable events use
separately specified control DTOs subject to the same reliability rules.

## Invariants

| Stable ID | Requirement |
| --- | --- |
| `C007-I01` | Check frame and message size at the transport, then envelope length, magic, exact version, opcode direction and flags before handing a body to Postcard. Accept one complete body and reject trailing bytes. |
| `C007-I02` | Use bounded readers for every collection and scalar. Validate declared counts and remaining bytes before allocating or decoding element arrays. Reject overflow, truncated bodies and unknown discriminants. |
| `C007-I03` | Attach actor, current lease and world from the server connection binding. No payload may override authority, position, combat effects or rewards. |
| `C007-I04` | Application sequenced messages have contiguous nonzero `ClientSeq` values starting at 1 per active session. Move and attack intentions share the sequence with resync. Hello and heartbeat do not consume it. Session replacement or reconnect starts a new sequence. Check increment, and close on gaps, repeats or exhaustion. |
| `C007-I05` | Only a reliable `RegionBegin` may establish an epoch. Initial region admission uses epoch 1. Transfer, teleport or valid resync establishes a strictly higher epoch. Snapshot `viewSeq` starts at 1 for each epoch and increases per produced snapshot. Gaps are allowed after unsent-view coalescence. Discard snapshots from an unestablished or stale epoch and repeated or earlier view sequences within the current epoch. |
| `C007-I06` | A full accepted snapshot replaces that connection's public membership for its epoch. Include its self row. Reject duplicate live entity IDs within the view and do not expose tokens, inventory, private revisions, account records or server handles. |
| `C007-I07` | A queued or decoded intention is not accepted until its authoritative application. Resolve admitted requests in sequence order. Accepted movement's effect or no-effect is represented in the snapshot that advances the terminal watermark past it. Rejected movement never advances the last applied movement watermark. |
| `C007-I08` | A resync never alters world position or authority. On acceptance, establish a new epoch through `RegionBegin` and send a new full view. Fence old-epoch work and resolve already admitted stale intentions as `StaleView` in sequence order. |

## Limits and open decisions

The foundation proposes ceilings of 512 B for client envelopes, 1,024 B
for server non-snapshot application envelopes and 9,216 B (9 KiB) for a
full snapshot, all inclusive of the 8 B envelope header. `rowCount` is
checked against 128 before any row storage allocation. Each occupied row
has a 64 B encoded ceiling. This permits at most `128 × 64 = 8,192 B` for
rows and leaves 1,024 B for the envelope and other fields under the
snapshot ceiling. Decode exactly the checked number of rows with no
additional collection prefix. v1.0 includes no variable-length strings,
blobs or nested collections. Counts and integers use bounded decoding and exact
types. The proposal becomes a tested default through maximum-size codec
fixtures and the P07 adapter checks.

## States and errors

The application handshake transitions awaiting hello → authenticated
awaiting region → active epoch → closing. A second hello, directional
mismatch, invalid sequencing or malformed message fails the protocol.
Reject incompatible wire headers before decoding application fields.
Report catalog mismatch to a known-version peer without disclosing
credentials, catalog contents or environment details. Use generic
admission denial for invalid credentials. A lost or outdated view may
request resync with the current known epoch, or epoch zero before the
first complete view. A client that records an already superseded epoch
may request another fresh view, subject to [C008](C008-transport-and-backpressure.md).
Wrong-world target resolution, stale epoch and rejected gameplay produce
bounded outcomes. If a fatal error cannot be reported within the queue
and write budget, close and allow normal reconnect.

## Concurrency and security

`lastResolvedClientSeq` is the highest contiguous terminal sequenced
request represented by the snapshot's authoritative state, or zero before
any. It stays session-scoped across view changes. A snapshot may cover an
accepted result before the client observes the reliable receipt only if
the world effect or no-effect is already represented. A reliable
`Accepted` receipt alone does not authorize retiring that movement from
prediction before the snapshot covers it.
`lastAppliedMoveSeq` is the greatest accepted movement setting applied in
the snapshot's epoch and includes zero when none has applied. See
[C009](C009-client-synchronization.md). The server alone determines both
watermarks. At enqueue and application, the server checks the current
lease and route under [C003](C003-identity-and-authority.md).
Decoding fails closed and does not capture raw payloads in logs.

## Persistence and compatibility

Wire frames, lease generation, epoch and sequence are process/session
state. They are not durable replay logs or economic operation IDs.
Reconnect binds a fresh session and restores durable state through the
owning contracts. v1.0 accepts exactly major 1/minor 0. Changing fields,
registry values or semantics requires a reviewed new version and fresh
fixtures. Never reuse retired opcodes or result discriminants. Supporting
overlapping versions or preserving unknown fields requires an explicit
compatibility decision.

## Acceptance and evidence

P06 must compare exact byte fixtures for every opcode, including nested
discriminants and minimum/maximum valid body lengths. Cover incorrect
version, flags, opcode direction, trailing bytes, invalid count before
allocation, truncated row, overlong integer, duplicate or missing self row,
wrong digest, and invalid sequence. P07/P08 test authenticated identity,
epoch fencing, reconnection and a rejected movement that is never replayed
after its terminal result. P04 records the decision only. Codec execution,
interop and replay evidence are pending.

## Planned implementation and evolution

P06 implements independent DTOs and bounded codec in
`tbg-world-protocol`. P07 maps server connection state to domain
intentions. P08 uses the same codec in native and browser adapters.
Region handoff and combat are verified in their implementation phases.
Additions to the registry, typed operation receipts, delta baselines or
version negotiation require a coherent wire revision.
