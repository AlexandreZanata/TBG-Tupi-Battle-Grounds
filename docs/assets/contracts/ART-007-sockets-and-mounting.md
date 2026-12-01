# ART-007 — Sockets and mounting

**ID** — `ART-007`

**Version** — 0.1.0

**Status** — Partially implemented. Socket export, checks, client resolution and attachment work for the rig probe. The Stylized Realism raptors export `socket_rider` and `socket_saddle`, `raptor_saddle` attaches at `socket_saddle`, and `human_base` exports the humanoid sockets with `socket_seat` (AF07). The LOD swap path is written but unexercised.

**Owner** — Origins asset pipeline maintainers.

**Consumers** — Templates, equipment, the client attachment system and presentation.

## Objective and scope

Define the named connection points of each family and how one asset is
attached to another, including a rider on a mount. Equipment rules are in
ART-008.

## Inputs and outputs

Input is the family's socket table and the anatomy landmarks that place
each socket. Output is socket nodes in every LOD file and the registry's
`sockets` map.

## Data format

A socket is an empty node named `socket_<key>`, parented to one joint, with
unit scale. In the rest pose its axes follow the asset convention: +Y away
from the surface or along a held item's main axis, +Z toward the asset
front or the item's facing, +X to complete a right-handed frame.

| Family | Socket | Parent joint | Purpose |
| --- | --- | --- | --- |
| `theropod_light_v1` | `socket_rider` | `spine_01` | Seat of a rider |
| `theropod_light_v1` | `socket_saddle` | `spine_01` | Saddle |
| `theropod_light_v1` | `socket_head_armor` | `head` | Head armor |
| `theropod_light_v1` | `socket_body_armor` | `spine_02` | Rigid body armor |
| `theropod_light_v1` | `socket_attack` | `jaw` | Bite point for effects |
| `theropod_light_v1` | `socket_fx` | `pelvis` | Center of mass for effects |
| `humanoid_v1` | `socket_weapon_right`, `socket_weapon_left` | `hand_r`, `hand_l` | Held items |
| `humanoid_v1` | `socket_head`, `socket_back`, `socket_hip` | `head`, `spine_03`, `pelvis` | Worn items |
| `humanoid_v1` | `socket_seat` | `pelvis` | Alignment point when mounted: the saddle contact between the thighs |

## Invariants

| Stable ID | Requirement |
| --- | --- |
| `ART-007-I01` | Every asset of a family exports that family's sockets by exact name, each under its declared joint. |
| `ART-007-I02` | Attaching sets the attachment's root transform equal to the socket's. An equipment asset has its origin at its attachment point and uses the asset axes, so no per-pair offset exists. |
| `ART-007-I03` | Sockets keep unit scale and are never animated directly. They move only with their joint. |
| `ART-007-I04` | Socket positions come from the wearer's anatomy, so a preset moves its own sockets. |
| `ART-007-I05` | All LOD files of an asset carry the same sockets under the same joints. During a LOD change the client first moves attachments to the owner, hidden, then removes the old scene, and re-binds them to the new socket. |
| `ART-007-I06` | When a socket is absent or the owner is not ready, the attachment stays hidden on the owner and the client reports the missing socket. It is never shown at a guessed position. |
| `ART-007-I07` | A rider aligns its `socket_seat` rest transform with the mount's `socket_rider`. Mounted clips then pose the rider relative to that seat. |
| `ART-007-I08` | Attaching, detaching or replacing a visual never changes an authoritative attribute (C011-I07, C014-I04). |

## Limits and open decisions

- `socket_seat` is an addition to the owner brief's humanoid list. It lets
  the client mount any rider on any mount without a per-pair table.
- ADR-0027 makes dismounting and mounting gameplay; the `mount` and
  `dismount` clips show those server states and decide nothing (ART-006-I01).
  They are authored in seat space against `raptor_forest` at scale 1: the
  ground lies `mounting.SEAT_HEIGHT_M` (1.48 m) below `socket_rider` and the
  rider stands `mounting.MOUNT_SIDE_M` (0.85 m) to the mount's left, +X in the
  asset frame (glTF +X is the asset's left: +Y up, +Z front).
- Fit scaling per socket is not allowed in v1.

## Compatibility

A family's socket table freezes with its skeleton. Adding a socket is a
minor family change. Removing or re-parenting one needs a new version.

## Errors

`sockets.missing` and `sockets.scale` reject a build. At runtime a
registry socket that is absent from the file is listed as missing on the
instance.

## Acceptance and required tests

Implemented: the rig probe's `socket_tip` is validated, resolved by the
client and reported, and an attached asset's origin matches the socket's
observed position while a clip bends the chain. Planned for AF07: a rider
on the raptor with saddle and weapon through movement and attack clips,
and a LOD change with attachments in place.

## Implementation paths

[`generators/probes.py`](../../../tools/assets/generators/probes.py),
[`validators/glb.py`](../../../tools/assets/validators/glb.py) and
[`assets/instance.rs`](../../../crates/tbg-world-client/src/assets/instance.rs).

## Evidence and limitations

[AF01 and AF09 evidence](../evidence/AF01-AF09-CLIENT.md) records
`socket_tip` and the attached probe's origin at the same observed position
during the `wave` clip. The LOD swap code has not run against a second LOD
because none exists. No orientation check of a socket's axes is automated
yet beyond the visible axis overlay.
