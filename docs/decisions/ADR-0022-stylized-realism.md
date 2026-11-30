# ADR-0022 — Stylized Realism and the sculpt-and-bake pilot

**Status** — Accepted for the SR track. The visual direction itself stays
**Proposed** until the owner chooses one of the three raptor proposals.

## Context

The forest raptor (template `theropod_light_pilot_v1`) is a 16-sided loft
of 2,176 triangles with a 512 px color-only atlas. It reads as a toy built
from primitives. The owner asked for a look closer to the scale, camera and
legibility of Dino Storm, with convincing anatomy, organic textures and
natural light, without copying any of its models, textures, maps or UI,
and without photorealism at any cost.
[Official reference](https://dinostorm.com/pt-br/)

## Decision

1. **Direction.** Origins adopts *Stylized Realism*: anatomically plausible
   creatures with natural proportions, organic scales and folds carried by
   normal maps, harmonious natural palettes, strong silhouettes and
   South American forest environments. ART-001 records the proposed
   invariants (version 0.2.0).
2. **Pipeline.** The Asset Factory sculpts in Blender and ships a baked
   runtime mesh: anatomical skeleton → signed-distance muscle masses →
   OpenVDB high-poly sculpt (kept in Blender) → symmetric decimation →
   region-seamed UVs → Cycles bakes of color, normal, roughness and
   occlusion → Game Rig with ownership weights → clips. No external 3D
   generation service is used. [Pipeline](../sr/PIPELINE.md)
3. **Versioning.** The new generator is template `theropod_light_pilot_v2`.
   It keeps the `theropod_light_v1` joint names and hierarchy, the clip
   names, the clip lengths, the 1.4 m/s walk reference and the bite contact
   at frame 7 of 30 Hz. The rest pose and mesh change, so it is a new
   template rather than an edit of v1. `raptor_forest` keeps its ID and moves
   to v2; v1 stays available for the AF03 presets.
4. **Variants.** Three proposals share one runtime topology, rig and clip
   set: `raptor_forest_a` (natural, earthy), `raptor_forest` (B,
   semi-realistic green, marked muscles; the current pilot) and
   `raptor_forest_c` (fantastic, contrasting bands). Only the sculpt's
   muscle definition and the paint differ.
5. **Runtime.** One material and one primitive per creature, 1024 px color
   and normal maps, a 512 px occlusion/roughness/metallic map, MikkTSpace
   tangents exported with the mesh. Skin is dielectric.
6. **Prototype controls.** The offline prototype camera can orbit and its
   keys move relative to the camera, snapped to the eight core facings.
   The online P11 client is unchanged.

## Consequences

- The raptor GLB grows from 0.37 MB to about 3.6 MB, inside the 4 MiB
  ART-010 asset budget, which leaves little room for LOD 1–2 files that
  embed their own textures. SR07 must measure shared or reduced textures.
- Visual review of every v2 asset returns to `pending` (ART-012-I04).
- Factory builds bake on the CPU with the configured two threads, about
  three minutes per raptor; the build timeout rises to 1,500 s.

## Reopen when

The owner rejects all three proposals, the runtime cannot hold the frame
budget with the baked materials on a declared target, or the byte budget
blocks LODs after SR07 measurements.
