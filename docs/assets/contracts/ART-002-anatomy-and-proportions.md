# ART-002 — Anatomy and proportions

**ID** — `ART-002`

**Version** — 0.1.0

**Status** — Draft. The landmark model is decided. Every range is proposed until a canonical model exists.

**Owner** — Origins asset pipeline maintainers.

**Consumers** — Template authors for meshes, skeletons, weights, sockets and clips.

## Objective and scope

Define how a family describes a body so that its mesh, skeleton, weights
and sockets come from the same numbers. Topology is in ART-003, bones in
ART-004 and ART-005.

## Inputs and outputs

- **Input** — The `anatomy` section of a recipe: one size in meters and
  dimensionless scale factors.
- **Output** — A resolved anatomical definition: named landmarks in
  authoring space and cross-section profiles along each body chain.

## Data format

A landmark is a named point such as `hip`, `shoulder`, `skull_base`,
`jaw_hinge`, `tail_tip`, `knee_l` or `ankle_l`. A chain is an ordered list
of landmarks with a cross-section per station. Left and right landmarks
mirror across the X = 0 plane. The mesh generator lofts the chains, the
armature builder places bone heads and tails on the same landmarks, the
weight painter uses the same stations, and socket placement reads the same
landmarks.

```json
{
  "anatomy": {
    "height_m": 1.8,
    "body_width_scale": 1.0,
    "head_scale": 1.15,
    "neck_length_scale": 1.0,
    "tail_length_scale": 1.2,
    "leg_length_scale": 1.05
  }
}
```

`height_m` is the height of the highest body point in the rest pose,
excluding equipment.

## Invariants

| Stable ID | Requirement |
| --- | --- |
| `ART-002-I01` | One anatomical definition drives mesh, skeleton, weights and sockets. No part re-derives a landmark from finished geometry. |
| `ART-002-I02` | Every parameter has a declared range and default in its template. A value outside the range rejects the recipe (ART-013-I02). |
| `ART-002-I03` | Across a family's whole parameter range the mesh keeps the same vertex count, connectivity and UV layout, and the skeleton keeps the same bones and hierarchy. |
| `ART-002-I04` | A body change that cannot keep ART-002-I03 creates a new family or a new major template version. |
| `ART-002-I05` | Bodies are symmetric across X = 0 in the rest pose. Asymmetry enters only through declared appearance options. |
| `ART-002-I06` | Visual size never sets a gameplay value. Footprint, reach, speed and health come from the gameplay catalog (C011-I07, C014-I04). |

## Limits and open decisions

| Family | Parameter | Proposed range | Proposed default |
| --- | --- | --- | --- |
| `theropod_light_v1` | `height_m` | 0.8 to 2.6 | 1.8 |
| `theropod_light_v1` | Each scale factor | 0.75 to 1.35 | 1.0 |
| `humanoid_v1` | `height_m` | 1.5 to 2.0 | 1.75 |
| `humanoid_v1` | Each scale factor | 0.85 to 1.2 | 1.0 |
| `humanoid_base_v1` | `female` | 0 to 1 | 0 (**Proposed**) |
| `humanoid_base_v1` | `age` | 0 to 1 | 0.35 (**Proposed**) |
| `humanoid_base_v1` | `brow_set`, `mouth_set`, `asymmetry` | -1 to 1 | 0 (**Proposed**) |

Rest poses are proposed as a neutral balanced stance for theropods and an
A-pose with arms about 40° below horizontal for humanoids. The validator
compares the exported height with `height_m` within a proposed 2%.

**Proposed — human body variation.** The survivor humans blend one set of
anatomical masses between a male base (`female` 0) and a female base
(`female` 1). At 1 the waist is 0.91 and the ribcage 0.94 of the male
width, the ribcage 0.93 as deep, the neck 0.88, the iliac crest and hip
tissue 1.16 wider, the seat 1.10 wider but only 1.07 deeper, the limb
bones 0.91 and the deltoids 0.86 as thick, with a modest bust and a
sternum bridge. The face follows the same blend: a smaller nose and chin,
a less flared jaw angle, fuller cheeks and lips, a softer brow and a
slimmer neck. Female recipes use heights of 1.60 to 1.68 m and male ones
1.68 to 1.85 m. Hands keep the shared digit layout and scale with height
only. `age` weathers the face (folds, jowls, greying, lentigines). The
skeleton stays `humanoid_v2`; joints still come from the warped anatomy.
`brow_set` and `mouth_set` bake a resting tone into the neutral face, and
`asymmetry` lifts one brow and narrows the other eye slightly. That is the
one declared facial asymmetry allowed by ART-002-I05; the body stays
symmetric. Garment paint lines are authored on the 1.75 m reference body.
The body bake undoes the variation before testing them, so boot tops,
aprons and collars land on the same garment parts at every height. The
survivor beard is a patch that only grows above `stubble` 1.8 and below
`female` 0.5, like the outfit hair. The remeshed survivor body already
varies its vertex count between recipes, so ART-002-I03 holds there for
the skeleton and the atlas layout but not for the vertex count (open).

The validator may report the ratio between the visual stance width and the
gameplay footprint as advice. It is never a gate, because the two are
allowed to differ.

## Compatibility

Presets of one family version are interchangeable for clips, sockets and
skinned equipment. Ranges may widen in a minor version when ART-002-I03
still holds. Narrowing a range that a published recipe uses needs a new
version.

## Errors

`recipe.invalid` for an out-of-range or unknown parameter. A generator
that cannot keep topology across the range fails its family test. The fix
belongs in the template, not in a per-recipe exception.

## Acceptance and required tests

Planned for AF03 and AF04: three presets of one family export the same
topology signature and bone list, their heights match their recipes, and
their extreme-range presets still pass ART-003 and the rig checks.

## Implementation paths

Planned under [`tools/assets/generators/`](../../../tools/assets/generators/)
with one package per family. The parameter table is in
[`factory/templates.py`](../../../tools/assets/factory/templates.py).

## Evidence and limitations

The three AF03 presets share the first anatomical profile and its export
signature, with named landmarks for limb roots and joint stations.
Extreme-range and deformation tests remain pending. [AF03 evidence](../evidence/AF03-THEROPOD.md)
