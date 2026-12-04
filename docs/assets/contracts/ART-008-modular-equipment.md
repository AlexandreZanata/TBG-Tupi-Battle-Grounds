# ART-008 — Modular equipment

**ID** — `ART-008`

**Version** — 0.1.0

**Status** — Draft. The registry `attach` field and its compatibility check exist. Rigid socket equipment ships (saddles, weapons, bags and, since ECO05, the raptor bone barding, checked against the mount's rig before the client draws it). Skinned equipment is undecided and no skinned armor is claimed.

**Owner** — Origins asset pipeline maintainers.

**Consumers** — Equipment templates, the client attachment system and presentation.

## Objective and scope

Define how saddles, weapons, accessories, armor and clothing are built once
and worn by every compatible body. Sockets are in ART-007.

## Inputs and outputs

Input is an equipment recipe and the families it targets. Output is an
`equipment` asset whose registry entry carries `attach`.

## Data format

```json
{ "attach": { "mode": "socket", "socket": "saddle", "rigs": ["theropod_light_v1"] } }
```

```json
{ "attach": { "mode": "skinned", "rigs": ["humanoid_v1"] } }
```

`socket` is the socket key without the `socket_` prefix. `rigs` lists the
skeleton families the item fits.

## Invariants

| Stable ID | Requirement |
| --- | --- |
| `ART-008-I01` | Rigid equipment attaches through one socket. Flexible clothing and armor are skinned to the wearer's family skeleton and follow its joints. |
| `ART-008-I02` | An item attaches only when the owner's rig is in the item's `rigs`, the socket key matches the item's, and the owner declares that socket. |
| `ART-008-I03` | A skinned item uses a subset of the family's joints by exact name and the same rest pose. |
| `ART-008-I04` | Bodies and NPCs are composed from base bodies and shared items. No unique full model is authored per NPC. |
| `ART-008-I05` | Equipment visuals never change an authoritative attribute. Gameplay equipment, if it ever exists, is defined in the gameplay catalog (C011-I07). |
| `ART-008-I06` | Detaching or replacing an item removes its entity and leaves the wearer's pose, clips and other items untouched. |

## Limits and open decisions

The first set is one saddle, one weapon, one head accessory and one simple
armor (AF07). Budgets are in ART-010.

- How the client binds a skinned item to the wearer's live joints must be
  proven on the pinned engine in AF07 before `skinned` is accepted.
- Hiding body regions under armor, per-preset fit and color variants are
  undecided.
- A one-slot-per-socket rule and slot names beyond the socket keys are
  undecided.

## Compatibility

An item lists families explicitly, so a new family never inherits
equipment by accident. Changing an item's socket or mode needs a new asset
ID (ART-011-I11).

## Errors

The compatibility check returns unknown asset, not attachable, incompatible
rig, wrong socket or missing socket. A registry entry with `attach` on a
non-equipment asset, or an equipment entry without it, is rejected as
`registry.malformed`.

## Acceptance and required tests

Implemented: the client contract test covers each compatibility outcome
with a saddle entry, and both validators accept and reject the equipment
vectors alike. Planned for AF07: real items on the raptor and the humanoid
in every clip.

## Implementation paths

`Registry::check_attachment` in
[`assets/registry.rs`](../../../crates/tbg-world-client/src/assets/registry.rs)
and the `attach` rules in
[`factory/registry.py`](../../../tools/assets/factory/registry.py).
Equipment templates will live under `tools/assets/generators/equipment/`.

## Evidence and limitations

The compatibility function is tested but the attachment system does not
call it yet, because the Asset Lab attaches a fixture to prove socket
following. AF07 wires the check into attachment when equipment exists.
