# ART-004 — Humanoid skeleton

**ID** — `ART-004`

**Version** — 0.2.0 (`humanoid_v2`, **Proposed**, HUMAN fidelity pass, 2026-12-04)

**Status** — `humanoid_v1` implemented by AF06: 27 joints, an A-pose rest, ownership skin weights. `humanoid_v2` (below) is published for the six humans of the HUMAN fidelity pass: the v1 body with an articulated hand. Deformation of extreme poses is reviewed in renders only.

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

### `humanoid_v2` (0.2.0)

`humanoid_v2` keeps every v1 joint except the merged `thumb_*` and
`fingers_*` bones, which become three joints per digit, 53 joints in all:

```text
hand_l ── thumb_01_l ── thumb_02_l ── thumb_03_l
       ├─ index_01_l ── index_02_l ── index_03_l
       ├─ middle_01_l ─ middle_02_l ─ middle_03_l
       ├─ ring_01_l ─── ring_02_l ─── ring_03_l
       └─ pinky_01_l ── pinky_02_l ── pinky_03_l       (and the same for _r)
```

- `_01` is the knuckle (MCP; CMC for the thumb), `_02` the middle joint
  (PIP; MP), `_03` the end joint (DIP; IP). Joint positions and the rest
  curl come from `tools/assets/generators/humanoid_digits.py`, scaled by
  each body's hand.
- Each digit flexes about one anatomical axis per joint; the knuckle also
  takes a second angle (finger spread, thumb opposition). Clips and the
  client pose a joint as `rest · second · flex` with the axes exported in
  `assets/presentation/hands.json` by `tools/assets/presentation/hands.py`.
- Named hand poses (RelaxedHand, OpenHand, ClosedGrip, Fist, SidearmGrip,
  TriggerPull, LongWeaponSupport, CrossbowSupport, BowGrip, BowStringGrip,
  BowRelease, ReloadInteraction, ObjectPickup, SaddleGrip, PalmPress) live in
  `tools/assets/generators/humanoid_hand_poses.py` with natural joint limits.
- Every body exports `socket_palm_l` and `socket_palm_r` on its hand bones in
  the ART-015 palm frame. The v1 grip and weapon sockets stay where they were.
- Skin: each phalanx owns its segment; palms, knuckles, tendons and nails are
  sculpted per digit (`humanoid/survivor/hands.py`).
- Equipment that fits a human declares both families (ART-008). v1 assets
  remain valid; the client binds digits only when all 30 exist.

## Invariants

| Stable ID | Requirement |
| --- | --- |
| `ART-004-I01` | Every humanoid body of one family version exports the same joints, names and hierarchy, with bone positions taken from its anatomy. |
| `ART-004-I02` | `root` sits at the asset origin with an identity rest transform and is never animated. `pelvis` carries body motion. |
| `ART-004-I03` | The Game Rig holds deform joints only. Controllers, IK targets and constraints stay in the Control Rig and are not exported. |
| `ART-004-I04` | Each vertex has at most four influences with normalized weights. |
| `ART-004-I05` | Body variations and clothing that cannot keep the joints of the family are rejected, not approximated. |

## Limits and open decisions

The proposed budget is 25 to 56 deform bones (ART-010; v2 uses 53). v1
hands use one thumb and one merged finger bone; v2 articulates every digit.
Facial and twist bones remain outside both versions.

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
