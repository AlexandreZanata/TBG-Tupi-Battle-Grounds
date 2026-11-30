# Sculpt-and-bake pipeline (Stylized Realism)

The Asset Factory builds creatures and environment models in Blender 4.5
LTS through declarative recipes and the existing CLI. Nothing calls an
external 3D generation service. A rebuild from the same recipe, generator
sources and Blender version is deterministic: field evaluation, OpenVDB
meshing, collapse decimation and CPU Cycles baking with a fixed seed.
[ADR-0022](../decisions/ADR-0022-stylized-realism.md)

```sh
python3 tools/assets/cli.py build raptor_forest      # sculpt, bake, rig, clips, validate, publish
python3 tools/assets/cli.py validate raptor_forest   # re-check the published bytes
python3 tools/assets/cli.py registry --check
```

## Stages

| # | Stage | Where | What stays in Blender |
| --- | --- | --- | --- |
| 1 | Anatomical skeleton | `generators/theropod_sr/skeleton.py` | — |
| 2 | Muscle masses as signed-distance primitives | `theropod_sr/flesh.py`, `sculpt/sdf.py` | — |
| 3 | High-poly sculpt: OpenVDB polygonization at 5 mm, one subdivision | `sculpt/surface.py` | The whole sculpt (about 0.5 M faces) |
| 4 | Runtime mesh: canonical field at 8 mm, symmetric collapse decimation to 6,800 triangles, plus claw and tooth shells | `theropod_sr/__init__.py`, `theropod_sr/keratin.py` | — |
| 5 | UVs: seams from anatomical regions, trunk midline and one medial cut per limb; angle-based unwrap; packing | `theropod_sr/uv.py` | — |
| 6 | Procedural skin on the sculpt: scales, dorsal scutes, throat folds, markings, eyes, gums | `theropod_sr/shading.py` | The node graph |
| 7 | Baking: tangent normal, base color and roughness traced from a per-vertex cage; occlusion from the runtime mesh | `sculpt/bake.py` | The cage |
| 8 | Materials: one glTF material, color 1024, normal 1024, ORM 512, metallic 0 | `sculpt/bake.py` | — |
| 9 | Game Rig `theropod_light_v1` at the new rest pose, ownership skin weights, at most four influences | `theropod_sr/rig.py`, `theropod_sr/weights.py` | — |
| 10 | Clips Idle, Walk and Attack baked at 30 Hz | `theropod_sr/motion.py` | — |
| 11 | LODs | Planned in [SR07](phases/SR07-LODS-AND-RENDERING.md) | — |
| 12 | GLB export with tangents, then the factory validator and registry | `exporters/gltf.py`, `validators/glb.py` | — |

## Why these choices

- **Distance fields** let anatomy be authored as named masses (thigh,
  caudofemoralis, calf, jaw muscles, brow) that blend smoothly, and they make
  skin weights a byproduct: a vertex belongs to the masses it lies on.
- **One canonical runtime mesh.** Every variant decimates the same
  canonical field, so topology, UVs, rig and clips are identical; a
  variant only changes the sculpt it bakes from and its paint.
- **Scales are never geometry.** They live in the sculpt's shader and reach
  the runtime only as normal, color and roughness texels.
- **Region seams** pack the atlas to about 70% coverage. Automatic island
  projection packed it to about 30%.
- **Rigid keratin.** Claws and teeth are explicit closed shells, rigid to
  one joint, so they never smear under skinning.

## Forest kit

`generators/forest_kit/` uses the same field, decimation and bake path
for trees with plank buttresses, faceted rocks, logs and shrubs, and
explicit per-vertex-colored blades for ferns and grass. Each model has one
material and stays closed, so all instances of a model batch together.

## Limits

- Distance-field meshing at 5 mm cannot represent features thinner than
  about 1 cm; that is why claws and teeth are explicit shells.
- Collapse decimation produces irregular triangles. Deformation is
  reviewed in clip renders; a joint-loop retopology remains future work.
- The bake samples four rays per texel; higher sample counts reduce PNG
  noise but lengthen builds.
