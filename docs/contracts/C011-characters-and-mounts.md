# C011 — Characters and mounts

**ID** — `C011`

**Version** — 0.1.0

**Status** — Partially implemented. P10 verifies the starter mount, authoritative combat health and durable safe-pad respawn. Tuning remains proposed.

**Owner** — Origins character and movement maintainers.

**Consumers** — Region simulation, session admission, persistence, replication, client synchronization and presentation.

## Scope

Define a persistent character with one preview mount it can ride or leave (ADR-0027) and
authoritative local movement. The first content set has one prehistoric mount,
proposed key `starter-mount`, shared by all preview characters. Character
creation is a server-owned development operation under C010 and C015. Mount
swapping, classes, equipment bonuses and progression trees are
planned beyond the foundation.

## Inputs and outputs

Durable input includes `(WorldId, CharacterId)`, typed mount `ContentId`,
validated location and `CharacterRevision` under
[C003](C003-identity-and-authority.md) and [C015](C015-persistence-and-migrations.md).
The immutable [C014 catalog](C014-content-and-assets.md) resolves the mount's
movement step, footprint and base maximum HP. Runtime state adds the regional
entity handle, integer center on the C004 plane, facing, desired direction and
the life-cycle state owned by [C012](C012-combat-and-life-cycle.md).

A [C007](C007-wire-protocol.md) `Move` expresses signed axes in `-1..=1`.
The authenticated connection supplies control and identity. Outputs are the
new authoritative position or unchanged bounded position, public view and
checkpoint candidate. Only [C016](C016-inventory-and-economy.md) can confirm
durable progress.

### Experience and Evolution forms (ADR-0024)

A character carries durable, non-decreasing experience. A mount definition
may list up to four Evolution forms with increasing experience thresholds
and non-decreasing footprints; each form is a public mount definition with
its own footprint and maximum HP and shares the base step and attack. The
current form is the last whose threshold the experience reached, applied
only where its footprint is walkable. Pads and passages are validated for
the largest form.

### Dismounting and mounting (ADR-0027)

The preview character may dismount and walk on foot. The rider is a
public definition carried by the mount definition, with its own step,
footprint, mount reach, climb times and landing offset.

| ID | Rule |
| --- | --- |
| `C011-R1` | Dismounting is a server-validated request: mounted, alive, outside a transfer, with room for a parked mount and a walkable landing to the left, right or rear. After the climb the mount is a parked entity where it stood and the rider stands on foot at the landing. |
| `C011-R2` | On foot the character moves with the rider's step and footprint and its public content is the rider. |
| `C011-R3` | Mounting needs the character's own parked mount within reach. After the climb the character rides where the mount stood, with the mount's form, and the parked entity is removed. |
| `C011-R4` | A request out of turn (mount while mounted, dismount on foot, any request mid-climb) is refused. |
| `C011-R5` | The character does not move while climbing; the climb shows as row action 4 or 5. |
| `C011-R6` | A rider on foot cannot strike and does not use passages; a parked mount is never a target. |
| `C011-R7` | Respawning ends mounted with the experience's form, and a character that leaves the region takes its parked mount. The riding state is not persisted. |

## Invariants

| Stable ID | Requirement |
| --- | --- |
| `C011-I01` | Resolve one mounted runtime character from the durable character identity and catalog. Reattachment to a resident character preserves its current state and cannot create a second entity or mount. |
| `C011-I02` | At the input phase, process authorized movement settings in C004 order. The final accepted setting for an actor in that tick determines the held direction. There is at most one movement integration per eligible actor per fixed simulation step, regardless of the number of intentions. |
| `C011-I03` | Derive displacement from checked integer mount parameters. For one nonzero axis use magnitude `s` cm per tick. For two use magnitude `floor(sqrt(floor(s² / 2)))` on each. Apply the requested signs. Two zero axes keep the actor stationary. |
| `C011-I04` | Sweep the square footprint along X, then Z, from the last accepted center. Reject the full component if it would cross an obstacle or the allowed bounds. Check Z from the resulting X position. Use C005 geometry with closed obstacle contact and allow a footprint fully within the closed region boundary. Other entities do not block movement in the preview. |
| `C011-I05` | Reset held direction to neutral on attach, detach, lease replacement, death, respawn and region handoff. A client or stale generation cannot supply a transform, mount definition, facing, HP, speed, reward or revision. |
| `C011-I06` | Derive facing from the last accepted nonzero displacement with C007's eight-direction convention. A wholly blocked or zero step keeps the previous facing. Use the same movement and facing rules for C009 local prediction. |
| `C011-I07` | Keep gameplay attributes in versioned content. Appearance changes cannot modify collision, speed, base HP or reward eligibility. The preview exposes no paid or cosmetic progression operation. |
| `C011-I08` | ADR-0047: an explorer's custom look is one validated 48-byte recipe recorded once, at onboarding or as an existing explorer's first customization, and permanent afterwards. A recorded look replaces the legacy preset for good: the account `appearance` action and the in-game `SelectAppearance` are refused (`RuleRejected` in game). The resident carries the recipe and its revision through reconnection, region passage, respawn and hot handoff; a look recorded while the explorer is online shows from its next admission. |
| `C011-I09` | ADR-0062: a movement setting carries a pace, walk or run, applied with its direction (I02). The authority alone decides whether the carrying body runs: the explorer on foot and the ridden dinosaur each hold a stamina pool; a tick runs only when the pace is run, a direction is held, the body is not winded and stamina is left. A running tick spends the authored amount and integrates the running step, the walking step scaled by the authored basis points inside the I03 bound; any other tick recovers. A body that spends its pool is winded and walks until it holds the authored share again. The rule is integer, reads only the held setting and the pool, and is the one C009 prediction replays. Stamina is not persisted and other bodies' stamina is not replicated. A catalog without running tuning never runs. |

## Limits and open decisions

All initial tuning is proposed and can change through validated C014
content. Units are C004 centimeters, logical ticks and integer HP.

| Field | Proposed default | Proposed validation bound |
| --- | --- | --- |
| Mount horizontal step `s` | 15 cm per tick, or 3 m/s on a single axis at 20 Hz | Integer 2–100 cm per tick |
| Diagonal step at default | 10 cm on each axis | Derived from `s`, with a squared length no greater than the cardinal step's squared length |
| Square footprint half extent | 40 cm | Integer 1–200 cm |
| Base maximum character HP | 100 | Integer 1–10,000 |
| Stamina pool (ADR-0062) | 1,000; a winded body runs again at 250 | Integer 1–10,000; recovery share 1 to the pool |
| Running step (ADR-0062) | Explorer 164 % of the walk, mount 140 % | 10,001–30,000 basis points; result inside 2–100 cm per tick |
| Stamina spent per running tick (ADR-0062) | Explorer 5, mount 4 | Integer 1 to the pool |
| Stamina recovered per tick (ADR-0062) | 2 walking, 4 resting | Integer 1 to the pool; resting no less than walking |

Use widened checked arithmetic for squares, candidate coordinates and
expanded obstacle boundaries. A pad must contain the full footprint and
start its sweep from a valid center. Visible style and display names stay
with C014/C022. Leveling, alternate mount stats and paid appearance are
separate future decisions.

## States and errors

Character admission validates its profile, spawn and one owning region
before publishing a mount. A valid setting may produce no displacement if
both axes are blocked. An invalid direction, stale lease, defeated actor or
fenced route cannot change held movement. A malformed catalog or invalid
recovery location follows the fail-closed C014/C018 path. Do not advance a
coordinate on overflow.

## Concurrency and security

The current region owner alone updates location and direction. Apply inputs
under the lease fence at the fixed step. Treat blocked movement as a valid
setting with an authoritative no-effect position, so C009 reconciliation
can retire it. Old route or session work cannot modify the new owner.

## Persistence and compatibility

Persist the profile's stable mount ID and confirmed location with its
character revision under C015. Runtime HP, cooldowns and direction are
transient. A new inactive hydration follows C018. A live resident reconnect
keeps its current HP and cooldown, with neutral controls until fresh
intentions arrive. A C017 operation updates location authority, and a C012
respawn uses a fenced same-region location update. Catalog upgrades require
C014 compatibility of saved definitions.

## ADR-0044 amendment (one physical set)

With Dynamic Body Contact:

- A mounted or dismounting explorer is one body: the ridden form's contact capsules, with the form's mass plus the rider's.
- An explorer on foot is the rider's 20 cm circle.
- A parked mount keeps its form's capsules and is anchored (mobility 0): others slide around it and nobody can drag it away.
- While a rider mounts or dismounts, the rider and the parked mount being mounted have mobility 0, so the saddle animation stays aligned.
- A disconnected rider in grace has no body.
- Explorers in passages, the stable yard and near arrival pads are ghosts.
- Physical values come from the species or form and never from genes.

## Acceptance and evidence

P06 core fixtures cover one move per tick with the latest ordered setting,
cardinal and diagonal speed, neutral controls, invalid axes, coordinate
overflow, contact at closed obstacle edges, sweeps across thin obstacles,
X/Z slide, and stale control after entity reuse. For the proposed default, `(+1,+1)` moves from a free
`(0,0)` to `(10,10)` cm in one step. See [P06 foundation evidence](../evidence/P06-FOUNDATION.md).

P07 hydrates the durable mount profile. P08 compares client prediction
and authoritative movement. P09 exercises mount identity and arrival
footprint across handoff. P10 wires health, combat and respawn.

## Planned implementation and evolution

The server and client reuse movement and catalog types from
`tbg-world-core`. Future mounts, visual slots and progression require new
policy and evidence.

### A single coat for each owned species

Under [ADR-0034](../decisions/ADR-0034-owned-stable-and-vault.md) the private stable lists only the character's own dinosaurs. The authority refuses selection of another coat or an unowned species. Ownership may have zero experience.

### Per-individual cosmetic customization (ADR-0055)

Under [ADR-0055](../decisions/ADR-0055-mount-customization.md) cosmetic body skins and saddle finishes are bound to each owned `MountInstanceId` (`tbg_origins.mount_instance_styles`), while unlocked skin entitlements belong to the character (`tbg_origins.mount_unlocked_skins`). Functional saddles and armor remain owned solely by ECO05 (`tbg_origins.mount_equipment`). Transferring custody of an individual clears its applied cosmetic style so the new owner receives an unpainted animal.
