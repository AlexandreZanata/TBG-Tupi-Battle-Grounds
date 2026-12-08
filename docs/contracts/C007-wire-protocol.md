# C007 — Wire protocol

**ID** — `C007`

**Version** — 0.1.0

**Status** — Partially implemented. Exact fixtures cover preview profiles 1.0 to 1.2. Local passage, combat and reward controls passed real WebSocket checks. Capacity evidence remains pending.

**Owner** — Origins protocol maintainers.

**Consumers** — Server admission and region owners, client transports and synchronization, and load-test clients.

## Scope

Define the protocol between one client session and the Origins server. The
wire DTOs carry values, intentions and authoritative results separately from
the WebSocket adapter, core state and durable storage. See
[C003](C003-identity-and-authority.md) for identity,
[C006](C006-aoi-and-replication.md) for public membership and
[C008](C008-transport-and-backpressure.md) for transport behavior. Snapshot
deltas exist from 1.21 (ADR-0048). Compressed messages, public account login
and cross-version negotiation are future work.

## Inputs and outputs

P10 selects the exact preview profile **1.2**. Byte 5 of its
envelope is `2`. Existing 1.0 and 1.1 fixtures remain historical
bytes. The following fields extend only their listed bodies.

| Body | P10 fields and position |
| --- | --- |
| `Welcome` | Append private `walletBalance: u64` and `walletRevision: u64` after the character ID. A balance is nonnegative and a revision is positive. Both fit a signed PostgreSQL `BIGINT`. |
| `Snapshot` | Insert recipient `selfAttackReadyTick: u64` before row count. The snapshot's authoritative tick and this readiness value drive the technical cooldown display. |
| `EntityRow` | Append `hp: u16`, `maxHp: u16` and `life: u8` after facing. Maximum HP is 1–10,000; HP is at most the maximum and zero exactly for life `3 Defeated`. Other life values are `1 Live` and `2 Returning`. Only the current authoritative view supplies public HP. |

Reliable server control `0x88 RewardNotice` is private to the
authorized beneficiary. Encode the 16 raw nonzero region-run UUID bytes,
positive `spawnOrdinal: u64`, and explicit `phase: u8` in that order.
Phases `1 Pending` and `3 Unavailable` have no suffix and convey no
committed effect. Phase `2 Committed` appends `delta: u64`,
`balanceBefore: u64`, `balanceAfter: u64`,
`revisionBefore: u64`, and `revisionAfter: u64` in that order.
All ordinal and receipt integers fit PostgreSQL signed `BIGINT`.
Delta and revisions are positive. Validate the exact balance addition
and one-step revision advance before accepting a committed notice.
Only an acknowledged database commit emits that phase.

An unavailable notice may be followed by an actual committed notice for
the same identity after reconciliation. The joining wallet belongs to
the current authenticated character. Never expose wallet or receipt
identity in public AOI rows. The existing frame, reliable queue, row
and count ceilings apply. See [ADR-0020](../decisions/ADR-0020-combat-wire-profile.md).


P09 selected exact wire profile **1.1** for the loopback preview. Byte 5
of its envelope is `1`. Wire 1.0 remains the historical byte fixture.
The v1.1 client and server require an exact version match. Existing
opcodes keep their v1.0 body bytes and limits. The new reliable
`0x87 TransferNotice` control has Postcard fields in this order:

| Field | Type and validation |
| --- | --- |
| `sourceEpoch` | Nonzero `u64` matching the currently established source view. |
| `destinationRegionId` | Nonzero `u64` for the destination selected by the authority. |
| `phase` | `u8`. `1 Pending`, `2 Rejected`, and `3 Aborted`. Other values are reserved. |

The notice is server-to-client. It has the same envelope limit and
FIFO policy as other reliable controls. Pending blocks new gameplay
intentions while the server keeps publishing its complete source view.
A rejected reservation or a durably aborted transfer restores source
interaction for the current epoch. On success the authorized destination
`RegionBegin` is the reliable completion, followed by a complete baseline.
A notice carries no transfer key, coordinates, revision or client-selected
authority. See [ADR-0019](../decisions/ADR-0019-passage-wire-profile.md).

The base v1.0 representation below describes the inherited envelopes.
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

### Version 1.3 (ADR-0024)

Client intent kind `0x03` is `Steer { dir_x: i8, dir_z: i8 }` with each
component in −127..=127; `Move` (kind `0x01`) is unchanged. The snapshot
header adds `self_experience: u32` after `self_attack_ready_tick`. Public
content ordinals 1 and 2 keep their meaning; Evolution forms and herd
species follow in catalog order. Every other layout matches 1.2 with the
minor version byte set to 3.

### Version 1.4 (ADR-0025)

Each snapshot `EntityRow` ends with `action: u8` (0 none, 1 strike,
2 charge windup, 3 charge); larger values are `InvalidAction`. Every other
layout matches 1.3 with the minor version byte set to 4.

### Version 1.5 (ADR-0027)

Intent kinds `0x04 Dismount` and `0x05 Mount` carry no payload and share
the movement watermark: an accepted request advances
`last_applied_move_seq` like a move. Row `action` adds 4 (mounting) and
5 (dismounting); 6 and above are `InvalidAction`. Row `life` adds
4 (parked mount, never a target). Every other layout matches 1.4 with the
minor version byte set to 5.

### Version 1.6 (ADR-0028)

Intent kind `0x06 ShootTarget` carries `(entity_id: u64, entity_generation: u64)`
with both values nonzero and fires the starter ranged weapon (Besta Tupi)
mounted or on foot. Row `action` adds 6 (shoot) and 7 (reload); 8 and above
are `InvalidAction`. Every other layout matches 1.5 with the minor version
byte set to 6.

### Version 1.11 (open-world hunting pilot)

The pilot requires an exact 1.11 envelope and gameplay catalog revision 12.
Server opcode `0x8a` carries a private inventory and the nearby ground drops
for the recipient's region epoch. Each full view replaces the previous list.
The decoder bounds the bag to 60 stacks and the visible list to 32 drops
before allocating either list. The transport applies the snapshot frame
size limit. A new client intention is unnecessary for proximity pickup.
[Canonical 1.11 fixtures](../../crates/tbg-world-protocol/tests/fixtures/v1_11.hex)
pin the inherited bytes and a minimal ground view.

### Version 1.12 (stable ledger)

Server opcode `0x8b` carries the recipient's private stable ledger
(ADR-0031, ADR-0032): `count: u8`, then that many
`(mountRef: u16, experience: u32)` pairs. `mountRef` is the public ordinal
of one of the recipient's own mount definitions. Pairs ascend strictly by
`mountRef`, at most 17 are sent, and a mount with zero experience is left
out, so one ledger has one encoding. Each ledger replaces the previous one
and belongs to the character, not to a region epoch. The control frame
limit applies. No client intention changes. Every inherited layout matches
1.11 with the minor version byte set to 12; a 1.11 peer is refused by the
exact version check.
[Canonical 1.12 fixtures](../../crates/tbg-world-protocol/tests/fixtures/v1_12.hex)
pin the inherited bytes, an empty ledger and a two-mount ledger.

### Version 1.26 (ADR-0053, ADR-0054)

The exact wire envelope uses minor byte `26` (`0x1a`). Both peers require
this version and the admitted catalog digest. The existing incompatible-client
path rejects older Hello frames. (The Living Skies and Lunar Frontier fronts
were written as 1.20 and 1.21; they ship together as 1.26 on the consolidated
0.9.1 base, after the appearance, delta, ranch and identity minors.)

Server opcode `0x98 ClimateSync` carries `world_id`, `region_id`,
`region_epoch`, `revision` and `virtual_time_ms` as `u64` in that order,
followed by `day_duration_ms`, `transition_elapsed_ms` and
`transition_duration_ms` as `u32`. Two parameter records `current` and
`target` follow. Each record carries temperature (`i16` tenths of a degree
Celsius), then `u16` humidity, cloud cover, cloud density, precipitation,
fog, visibility, wind bearing, sustained wind, gust, storm and wetness.
Fractions are in permille, wind speed is in cm/s and bearing increases
clockwise from positive Z over 65,536 values. The sample ends with
`lunar_phase_offset_turns: u16` in one full turn of 65,536 units. The client
advances this offset with the absolute virtual time and the catalog lunar
period. It stays the same in each region and after restart. It contains no
private climate seed. See [C029](C029-living-skies.md) and
[C030](C030-lunar-frontier.md).
The maximum canonical climate payload is 114 B, or 122 B with the eight-byte
envelope. The climate sample has its own transport slot. Snapshot and
reliable control bodies keep their inherited layouts.
[Canonical 1.26 fixtures](../../crates/tbg-world-protocol/tests/fixtures/v1_26.hex)
pin the inherited bytes, the identity frame and the climate sample.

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

P06 fixtures compare exact bytes for each opcode and nested intention
at its shortest and longest valid forms. They exercise version, flags,
direction, digest mismatch, noncanonical integers, trailing bytes, count
bounds before allocation, truncated rows and stale sequences. See
[P06 foundation evidence](../evidence/P06-FOUNDATION.md).

P07/P08 exercise authenticated identity, transport limits, epoch fencing,
reconnection and terminal movement rejection across runtime adapters.
P09 and P10 exercise handoff and combat messages in their owning
runtime flows.

## Planned implementation and evolution

P07 maps server connection state to domain intentions using the bounded
`tbg-world-protocol` codec. P08 uses the same codec in native and browser adapters.
Additions to the registry, typed operation receipts, delta baselines or
version negotiation require a coherent wire revision.

### Version 1.13

The private Outpost Vault response carries the owner's bag, stored items, wallet and weapon carriage. Forage includes the owner's current carried ordinals, occupied places and revision. Stable rows can represent owned mounts with zero experience. [Personal Outpost Vault](C016-outpost-vault.md) and [canonical 1.13 fixtures](../../crates/tbg-world-protocol/tests/fixtures/v1_13.hex)

### Version 1.20 (ADR-0047)

`EntityRow.appearance` accepts ordinal `3 CUSTOM`, with or without the
`0x80` local-preference bit; a higher ordinal is `InvalidOrdinal`. A
custom row adds no byte to a snapshot: the look travels in server opcode
`0x93 Appearance`, `entityId: u64`, `entityGeneration: u64`,
`revision: u32`, then the 48 recipe bytes as fixed fields. Ids,
generation and revision are nonzero and the recipe passes the structural
check of the one `tbg-world-core` decoder (length, schema, frame,
sliders, reserved bytes), or decoding fails with `InvalidIdentity` or
`InvalidAppearance`. Catalog identifiers are checked by the receiver
against its own catalog. The notice is a reliable control within the
control frame limit; it belongs to the current region epoch, so a client
drops its recipes with every `RegionBegin` and the server resends what
the view still shows (C006). No client intention changes; the legacy
`SelectAppearance` stays limited to ordinals 0 to 2. Every inherited
layout matches 1.19 with the minor version byte set to 20.
[Canonical 1.20 fixtures](../../crates/tbg-world-protocol/tests/fixtures/v1_20.hex)
pin the inherited bytes and the shortest and longest notices.

### Version 1.21 (ADR-0048)

Server opcode `0x94 SnapshotDelta` carries a snapshot as the difference from
the previous snapshot written on the same connection, the baseline. Its body:
the baseline's `viewSeq` low byte, then wrapping differences of `viewSeq`,
`serverTick`, `lastAppliedMoveSeq`, `lastResolvedClientSeq`,
`selfAttackReadyTick` (`u64` varints) and `selfExperience` (`u32`), then
`entered: u8`. Then two row sets: the baseline rows that left, and the kept
rows that changed. A set over `n` rows is a `u8` count followed by, whichever
is shortest, one byte per member gap, one byte per non-member gap, or a
`ceil(n/8)`-byte little-endian bitmap; empty when `n` is zero. Each changed row
has a `u16` field mask (bit 0 `x`, 1 `z`, 2 facing, 3 action, 4 action
sequence, 5 HP, 6 rider pose, 7 life, 8 weapon, 9 content, 10 maximum HP, 11
PvP flags, 12 appearance, 13 level, 14 standing) and the flagged fields in bit
order: positions as `i32` zigzag differences from the predicted position,
the action sequence as a wrapping `u16` difference, every other field whole.
The entered rows follow as full `EntityRow` values. Rows match by entity ID
and generation; the result merges kept and entered rows by ID and must pass
the full snapshot's validation. The predicted position of a kept row is its
baseline position plus its last movement scaled by the tick interval, in
integer arithmetic, and zero movement after a full snapshot. A reader without
a baseline refuses a delta with `UnexpectedMessage`, a baseline byte that
differs with `StaleView`, and a non-canonical body (a flagged field that does
not change, an empty mask, a set not in its shortest form) with
`NonCanonical`. The frame shares the 9 KiB snapshot ceiling. A writer sends a
full `0x83` snapshot on a new connection driver, after writing a
`RegionBegin`, for another epoch, or when the delta would not fit; both ends
drop the baseline at each `RegionBegin`. Every inherited layout matches 1.20
with the minor version byte set to 21.
[Canonical 1.21 fixtures](../../crates/tbg-world-protocol/tests/fixtures/v1_21.hex)
pin the inherited bytes and a baseline with two deltas.

### Version 1.27 (ADR-0055)

Adds per-individual cosmetic mount customization on top of 1.26 without
duplicating ECO05 functional equipment (`0x10` / `0x90`):

- Client intent kind `0x14 MountCustomize(MountIntent)`: `mount_instance_id`
  (`u64`, nonzero bigint), `action` (`0` Browse, `1` ApplySkin(`u16`), `2`
  UnlockSkin(`u16`, nonzero), `3` ApplySaddleSkin(`u16`), `4` RestoreDefaults),
  optimistic `revision` (`u64`, `0` for Browse, nonzero bigint for mutations),
  and 16-byte `operation` (`[0; 16]` for Browse, canonical UUIDv7 for mutations).
- Server opcode `0x99 MountCustomization`: private `MountCustomizationView`
  carrying `client_seq`, `mount_instance_id`, `MountResult`, `MountStyle`
  (`skin: u16`, `saddle_skin: u16`, `revision: u64`), and up to 64 strictly
  ascending `MountSkinOption` entries (`definition`, `unlocked`, `has_token`).
- Server opcode `0x9a MountStyles`: public AOI change-only cosmetic styles
  carrying `region_epoch` and `1..=32` `MountStyleRow` entries in strictly
  ascending `entity_id` order (`entity_id`, `entity_generation`, `skin`,
  `saddle_skin`; `(0, 0)` clears a departed or reset style).

Every inherited layout matches 1.26 with the minor version byte set to 27
(`0x1b`).
[Canonical 1.27 fixtures](../../crates/tbg-world-protocol/tests/fixtures/v1_27.hex)
pin the inherited frames alongside `MountCustomize`, `MountCustomization`, and
`MountStyles`.

### Version 1.28 (ADR-0056)

Adds human equipment, dyes, outfitter workshop wear offers, a 72-slot bag
ceiling, and 32 KiB server non-snapshot frames on top of 1.27:

- Client intent kind `0x15 Outfit`: `(revision: u64, action: OutfitAction)` to
  inspect, wear, remove, or dye the explorer's equipment across 14 wear slots
  (`0..=13`, dyes `0..=63`).
- Server opcode `0x9b Outfit`: private `OutfitView` carrying the owner's worn
  and wearable `WearCard` entries, authoritative on-foot stat totals, result
  code, and monotonic revision.
- Server opcode `0x9c Attire`: public `AttireNotice` outside movement snapshots
  (`entity_id`, `entity_generation`, `revision`, and up to 14 visible
  `(slot, visual, dye, pattern)` pieces), governed by the same per-epoch notice
  book and per-tick cap as `0x93 Appearance`.

Every inherited layout matches 1.27 with the minor version byte set to 28
(`0x1c`).
[Canonical 1.28 fixtures](../../crates/tbg-world-protocol/tests/fixtures/v1_28.hex)
pin the inherited frames alongside `outfit_wear`, `attire_notice_empty`, and
`attire_notice_max`.

### Version 1.30 (ADR-0062)

Adds authoritative running pace and carrying-body stamina on top of 1.29
(Lawless Frontier, ADR-0057):

- Client intent kind `0x1c Sprint`: `(dir_x: i8, dir_z: i8)`, with the same
  steering bounds (`-127..=127`) as `0x03 Steer`. `Steer` keeps meaning a
  walking pace; `Sprint` asks the authority to run in that held direction. The
  wire carries no speed or stamina claim.
- Server opcode `0x83 Snapshot`: appends `self_stamina: u16` (unsigned varint)
  to the snapshot header immediately after `self_experience` and before
  `row_count`. Bits `0..=14` hold what is left of the carrying body's stamina
  pool; bit 15 (`0x8000`) is set while that body is winded and forced to walk
  until it reaches `recover_at`. Zero when the catalog defines no running rule.
  Only the recipient sees its own value; entity rows are unchanged.
- Server opcode `0x94 SnapshotDelta`: appends `self_stamina: i16` (zigzag
  signed varint) to `DeltaHeader` immediately after `self_experience` and
  before `entered`, holding the wrapping difference
  `view.self_stamina.wrapping_sub(baseline.self_stamina) as i16` so small
  per-tick drains and recoveries fit in one byte.

Every inherited layout matches 1.29 with the minor version byte set to 30
(`0x1e`).
[Canonical 1.30 fixtures](../../crates/tbg-world-protocol/tests/fixtures/v1_30.hex)
pin the inherited frames, updated snapshots and deltas, and `sprint_min`,
`sprint_max`, `sprint_out_of_range`, `snapshot_stamina_winded`,
`delta_stamina_drain`, and `delta_stamina_recover`.

### Version 1.31 (ADR-0063)

Completes the five justice statuses and adds server-defined nameplate colors on
top of 1.30 (ADR-0062):

- Server opcode `0x81 Welcome`: appends `nameplate_colors: [[u8; 3]; 5]`
  (15 fixed sRGB bytes) immediately after `wallet_revision`, indexed by
  `Reputation` wire code (`0` Citizen, `1` Vigilante, `2` Outsider,
  `3` Fugitive, `4` Bandit). Sent once per connection; zero bytes added to
  snapshots or deltas.
- `EntityRow.standing: u8` preserves its 1-byte layout:
  - Bits `0..=4` (`STANDING_STATUS_MASK = 0x1f`) carry a compact status code
    `0..=7`: `0` Citizen, `1` Vigilante, `2` Outsider, `3` Fugitive,
    `4..=7` Bandit notoriety `1..=4`. Codes `8..=31` are rejected with
    `WireError::InvalidOrdinal`.
  - Bit `5` (`STANDING_INITIATOR`) remains the combat-initiator flag.
  - Bits `6..=7` (`STANDING_CARGO_SHIFT = 6`) remain the 2-bit mount cargo
    visual tier (ADR-0057).
- `Record.reputation` inside `0x91 Life` expands to `0..=4` (`0` Citizen,
  `1` Vigilante, `2` Outsider, `3` Fugitive, `4` Bandit); `notoriety` is
  `0..=4` and must be `0` unless `reputation == 4`.
- `WantedRow.notoriety` inside `0x92 Wanted` expands to `0..=4`, where `0`
  denotes a `Fugitive` and `1..=4` denote `Bandit` notoriety tiers.

Every other layout matches 1.30 with the minor version byte set to 31 (`0x1f`).
[Canonical 1.31 fixtures](../../crates/tbg-world-protocol/tests/fixtures/v1_31.hex)
pin the inherited frames, updated `welcome_min` / `welcome_max`, and the
ADR-0063 justice standing and custom palette frames.

### Version 1.32 (ADR-0064)

Adds server-authoritative map discovery and Explorer City survey chart commerce
on top of 1.31:

- Client intent kind `0x1d Discovery`: `(revision: u64, action: DiscoveryAction)`
  where `DiscoveryAction` is `Inspect` (`revision` may be `0`) or
  `BuyChart { region_id: u16, payment: ChartPayment }` (`region_id > 0`,
  `revision > 0`; `ChartPayment` is `Resources` or `Coins`).
- Server opcode `0xa4 Discovery`: `DiscoveryView` carrying `epoch`, `revision`,
  `result` (`DiscoveryResult`), `reveal_radius_cm`, `cell_size_cm`, bounded
  per-region `RegionDiscovery` bitsets (`<= 32` regions, `<= 512` bytes per
  region), and Explorer City `ChartOffer` rows (`tc_cost`, `wood_cost`,
  `fiber_cost`, `owned`).
- `Snapshot` (`0x83`), `SnapshotDelta` (`0x94`), and `EntityRow` are unchanged
  (zero per-tick overhead).

Every inherited layout matches 1.31 with the minor version byte set to 32 (`0x20`).
[Canonical 1.32 fixtures](../../crates/tbg-world-protocol/tests/fixtures/v1_32.hex)
pin the inherited frames and the ADR-0064 discovery frames.

### Version 1.33 (ADR-0067)

Adds the Chronicles of the Frontier quest journal on top of 1.32:

- Client intent kind `0x1e Chronicles`: `(revision: u64, action: ChronicleAction)` where the action is `Inspect`,
  `Accept { quest }`, `Abandon { quest }`, `Track { quest: Option }`, `Claim { quest }`, `Talk { npc }`,
  `Deliver { npc }`, `Ui { action }` (eight interface acknowledgements) or `Ack { seq }`. Every id is a catalog id of
  `1..=48` bytes matching `[a-z][a-z0-9_-]*`; the revision is `<= i64::MAX`. The client never reports progress.
- Server opcode `0xa5 Chronicles`: `ChroniclesView` carrying `revision`, `result`, `full`, `campaign`, `tracked`,
  bounded rows (`<= 24` active quests with `<= 36` objective counts, `<= 256` claimed/closed/offered ids, `<= 64`
  trust rows and titles, `<= 96` markers, `<= 8` notices in ascending `seq`), the authority's clock (`now_unix`, UNIX
  seconds, the only time source for contract countdowns) with the contract period ends and paid coins, and the new
  `wallet_balance` after a paying claim. `full = true` replaces the journal; `false` patches it. `tracked` is the
  current tracked quest in every view, full or patch (`None` means nothing is tracked), so a client replaces it
  without merging.
- `Snapshot` (`0x83`), `SnapshotDelta` (`0x94`) and `EntityRow` are unchanged (zero per-tick overhead). The
  `0xa5` frame may exceed `MAX_CONTROL_FRAME` and is bounded by `MAX_SERVER_FRAME`; the server pages nothing and
  keeps the catalog below the documented bounds.

Every inherited layout matches 1.32 with the minor version byte set to 33 (`0x21`).
[Canonical 1.33 fixtures](../../crates/tbg-world-protocol/tests/fixtures/v1_33.hex)
pin the inherited frames and the ADR-0067 Chronicles frames.

### Version 1.34 (ADR-0070)

Adds the Ancestral Arena on top of 1.33:

- Client intent kind `0x1f Arena`: `(action: ArenaAction)` where the action is `Inspect`, `Enter`, `Leave`,
  `Invite { character_id, group }`, `Accept { invite }`, `Dismiss { invite }` or `SetInvites { accepting }`.
  `character_id` is `1..=i64::MAX`; invitation ids are nonzero. The client never reports a hit, a knockout or a
  result: the region authority decides every one.
- Server opcode `0xa6 Arena`: `ArenaView` carrying `epoch` (nonzero), `result`, `region_id` (nonzero), the
  viewer's `entrant` flag and `bout: Option<(id, side < 2)>` (present only for an entrant), rejoin and clearance
  seconds, the challenge switch, the free-field fighter count, the viewer's `ArenaRecord` (wins, losses, draws,
  knockouts) and bounded rows: `<= 8` incoming and `<= 8` outgoing challenges, `<= 8` bouts with `1..=8`
  fighters a side, and `<= 63` challengeable explorers. Names are display names of `<= 48` bytes without control
  characters.
- `Snapshot` (`0x83`), `SnapshotDelta` (`0x94`) and `EntityRow` are unchanged: fighters' health travels in the
  ordinary entity rows. The `0xa6` frame may exceed `MAX_CONTROL_FRAME` and is bounded by `MAX_SERVER_FRAME`.

Every inherited layout matches 1.33 with the minor version byte set to 34 (`0x22`).
[Canonical 1.34 fixtures](../../crates/tbg-world-protocol/tests/fixtures/v1_34.hex)
pin the inherited frames and the ADR-0070 arena frames (`arena_intent_invite`, `arena_intent_enter`,
`arena_view`).
