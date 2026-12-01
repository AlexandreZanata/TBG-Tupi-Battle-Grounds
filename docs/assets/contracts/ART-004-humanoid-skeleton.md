# ART-004 — Humanoid skeleton

**ID** — `ART-004`

**Version** — 0.1.0

**Status** — Implemented for `humanoid_v1` by AF06 (`human_base`): the 27 joints below, an A-pose rest, ownership skin weights. Deformation of extreme poses is reviewed in renders only.

**Owner** — Origins asset pipeline maintainers.

**Consumers** — The humanoid template, humanoid clips, skinned equipment and mounting.

## Objective and scope

Define the single skeleton shared by every humanoid body of family
`humanoid_v1`, so that clips, clothing and mounting work for all of them.
Creature skeletons are in ART-005 and sockets in ART-007.

## Inputs and outputs

Input is the humanoid anatomy of ART-002. Output is a Game Rig of deform
joints and a Control Rig used only for authoring.

## Data format

Proposed deform bones, 27 in total, in lowercase snake case with `_l` and
`_r` for sides:

```text
root
└── pelvis
    ├── spine_01
    │   └── spine_02
    │       └── spine_03
    │           ├── neck
    │           │   └── head
    │           ├── clavicle_l ── upperarm_l ── forearm_l ── hand_l ── thumb_l, fingers_l
    │           └── clavicle_r ── upperarm_r ── forearm_r ── hand_r ── thumb_r, fingers_r
    ├── thigh_l ── shin_l ── foot_l ── toe_l
    └── thigh_r ── shin_r ── foot_r ── toe_r
```

## Invariants

| Stable ID | Requirement |
| --- | --- |
| `ART-004-I01` | Every humanoid body of one family version exports the same joints, names and hierarchy, with bone positions taken from its anatomy. |
| `ART-004-I02` | `root` sits at the asset origin with an identity rest transform and is never animated. `pelvis` carries body motion. |
| `ART-004-I03` | The Game Rig holds deform joints only. Controllers, IK targets and constraints stay in the Control Rig and are not exported. |
| `ART-004-I04` | Each vertex has at most four influences with normalized weights. |
| `ART-004-I05` | Body variations and clothing that cannot keep the joints of the family are rejected, not approximated. |

## Limits and open decisions

The proposed budget is 25 to 50 deform bones (ART-010). Hands use one
thumb and one merged finger bone so that a grip closes around a weapon.
Facial bones, twist bones and individual fingers are outside v1. AF06
decides the final list and the rest pose of ART-002.

## Compatibility

Once the first canonical humanoid passes its gate the list is frozen for
`humanoid_v1`. Adding, removing or renaming a joint creates `humanoid_v2`.
Skinned equipment declares the families it fits (ART-008).

## Errors

`rig.bones` when the exported joints differ from the family, `rig.weights`,
`rig.influences` and `rig.unweighted` for weight defects.

## Acceptance and required tests

Planned for AF06: two body variations export the same joint set, pass the
weight checks and hold extreme poses of shoulders, elbows, hips and knees
without collapse in real renders.

## Implementation paths

Planned under `tools/assets/skeletons/` and `tools/assets/rigging/`. The
joint check already exists in
[`validators/glb.py`](../../../tools/assets/validators/glb.py).

## Evidence and limitations

None for humanoids. The exact-joint-set check is exercised by the rig
probe only.
