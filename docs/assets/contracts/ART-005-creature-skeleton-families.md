# ART-005 — Creature skeleton families

**ID** — `ART-005`

**Version** — 0.1.0

**Status** — Partially implemented on the forest raptor pilot.

**Owner** — Origins asset pipeline maintainers.

**Consumers** — Creature templates, clips, sockets, equipment and the client registry.

## Objective and scope

Define skeleton families for creatures and the rules every family obeys.
A family owns one template, one skeleton, one clip library and one socket
set at one major version. The registry `rig` records that family ID.
The forest raptor recipe selects the `theropod_light_pilot_v1`
export template, which binds the `theropod_light_v1` Game Rig.

## Inputs and outputs

Input is the family anatomy of ART-002. Output is a Game Rig with the
family's joints and a Control Rig for authoring.

## Data format

`theropod_light_v1` baseline of 20 joints from the owner brief, with eight
proposed refinements marked `+`, for 28 in total:

```text
root
└── pelvis
    ├── spine_01
    │   └── spine_02
    │       ├── neck_01 ── neck_02 ── head ── jaw
    │       ├── arm_l ── forearm_l+ ── hand_l+
    │       └── arm_r ── forearm_r+ ── hand_r+
    ├── thigh_l ── shin_l ── foot_l ── toe_l+
    ├── thigh_r ── shin_r ── foot_r ── toe_r+
    └── tail_01 ── tail_02 ── tail_03 ── tail_04 ── tail_05+ ── tail_06+
```

| Family | Body plan | State |
| --- | --- | --- |
| `theropod_light_v1` | Light biped with tail, such as a raptor | Forest pilot Game Rig, AF04 partial |
| `quadruped_v1` | Four-legged, such as a triceratops | Proof of expansion, AF11 |
| `theropod_heavy_v1`, `sauropod_v1`, `flying_creature_v1` | Heavy biped, long neck, winged | Roadmap only |

## Invariants

| Stable ID | Requirement |
| --- | --- |
| `ART-005-I01` | Incompatible anatomies get separate families. No universal skeleton is stretched over them. |
| `ART-005-I02` | Every asset of one family version exports exactly that family's joints, names and hierarchy. |
| `ART-005-I03` | `root` sits at the asset origin with an identity rest transform and is never animated. |
| `ART-005-I04` | The Game Rig holds deform joints only. IK, constraints and controllers stay in the Control Rig and are not exported. |
| `ART-005-I05` | Weights come from the anatomy's regions and stations, are normalized and symmetric, and use at most four influences. Blender's automatic weights are not the only method. |
| `ART-005-I06` | A clip is valid for another family only after its rest pose, proportions and bindings are checked there. Equal bone names prove nothing. |
| `ART-005-I07` | All LOD files of an asset keep the full family skeleton, so sockets and clips do not depend on the LOD. |

## Limits and open decisions

Proposed budgets are 25 to 40 deform bones for light theropods (ART-010).
AF04 fixes the `theropod_light_v1` list against deformation tests before
the family is marked Implemented. Bone reduction at far LODs is a possible
later change to ART-005-I07 that would need its own evidence.

## Compatibility

A family's joint list freezes when its canonical model passes its first
gate. Any later change creates a new major version with its own clips and
sockets. Adding a family changes neither the registry, the CLI, the
equipment rules nor the Asset Lab (ART-013-I08).

## Errors

`rig.bones`, `rig.skins`, `rig.weights`, `rig.influences` and
`rig.unweighted`.

## Acceptance and required tests

Planned for AF04: the three raptor presets export the same joints, pass the
weight checks, and hold extreme jaw, neck, tail and leg poses in real
renders. Planned for AF11: a quadruped runs the same pipeline with no
change to shared modules.

## Implementation paths

The forest pilot Game Rig is built in
[`generators/theropod/rig.py`](../../../tools/assets/generators/theropod/rig.py).
The family table lives in
[`factory/templates.py`](../../../tools/assets/factory/templates.py).

## Evidence and limitations

The family mechanism is exercised by the fixture family `probe_rig_v1`,
with four joints, whose renamed joint is rejected in the tests. The
forest raptor exports its deform joints and normalized regional weights
through the pilot template. The agile and robust presets remain static
and the family-wide gate stays open.
[Prototype report](../../phases/RAPTOR-PROTOTYPE-01-REPORT.md)
