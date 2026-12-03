# Survivor faces in the launcher and world

The Explorer, Soldier, Adventurer, Grower, Storekeeper and Carter share the same articulating facial topology. Each character's existing recipe controls the width of the skull and mandible, nasal projection, brow prominence, chin, cheek volume, skin pigment, stubble and costume. Their existing head joint carries the entire face and groom. Equipment sockets and the 16 body clips retain their names and hierarchy.

The master is editable in [Blender](../../asset_source/characters/anatomical-head.blend). Its neutral shape and nine facial actions derive from the CC0 MakeHuman hm08 head and MPFB 2.0.17 facial action units. The compressed factory input retains the original head quads and source-space displacements. A second compact input contains 4,027 facial triangles. Its protected lid and lip margins retain the actions after Blender's weighted reduction. A two-level subdivision of the master supplies the shared tangent relief and occlusion on the exterior facial chart. The Factory blends that projection with tone-normalized skin variation, fine lines, roughness, lip and oral mucosa, and individually seeded eyebrow strokes. The [complexion swatch](../../asset_source/characters/skin_detail.md) and [asset notice](../../THIRD_PARTY_NOTICES.md) record the sources.

The ocular globes have independent sclera, limbus, iris and pupil geometry beneath the lids. The textured follicle transition, swept scalp, terminal knot and alpha-tested overlapping filament strips are fitted to the skull. Headwear takes the place of the outer scalp layers on the Soldier, Grower and Carter. LOD0 exports an all-zero neutral rest pose plus `Relaxed`, `Alert`, `Focused`, `SmileSubtle`, `Pain`, `Effort`, `BlinkLeft`, `BlinkRight` and `JawOpen`. LOD1 keeps a static face and a 256-pixel-high body atlas. Both levels use the existing client material and offline mip pipeline.

## Matched Linux Blender capture

The Explorer is shown at frame 3 of the same Idle clip, with matched camera directions, scale and studio lights. The second row uses the published near GLB. The paired blink image shows zero and full closure of both lid targets.

![Original and new Explorer from front, three-quarter and profile](media/cinematic-menu/face-angles.webp)

![Neutral and closed eyelids on the published Explorer](media/cinematic-menu/face-blink.webp)

## Reproduction

The normal production build runs from the committed sources. Building the six character IDs, refreshing the roster images and baking the offline mip tails reproduces the runtime pipeline. The source preparation commands are needed only when editing or replacing the master input.

```sh
python3 tools/assets/cli.py build human_base frontier_soldier relic_scout farmer_grower farmer_storekeeper farmer_carter
python3 tools/assets/world_surfaces/bake.py
python3 tools/assets/cli.py roster human_base
python3 tools/assets/cli.py roster frontier_soldier
python3 tools/assets/cli.py roster relic_scout
blender -b -t 2 --python-exit-code 1 -P tools/assets/previews/human_study.py -- assets/characters/human_base/lod0.glb /tmp/origins-face face-angles
```

To reproduce the trimmed master from an unpacked MPFB 2.0.17 release, point the first argument at its `src/mpfb/data` folder. The template also accepts these outputs as direct, committed Factory inputs.

```sh
python3 tools/assets/generators/humanoid/survivor/prepare_head.py "$MPFB_DATA" asset_source/characters/anatomical-head.npz
blender -b -t 2 --python-exit-code 1 -P tools/assets/generators/humanoid/survivor/retopology.py -- asset_source/characters/anatomical-head.npz asset_source/characters/anatomical-head-runtime.npz
blender -b -t 2 --python-exit-code 1 -P tools/assets/generators/humanoid/survivor/bake_face.py -- asset_source/characters/anatomical-face-relief.png
blender -b -t 2 --python-exit-code 1 -P tools/assets/previews/facial_source.py -- asset_source/characters/anatomical-head.blend
```

## Scope

The face uses game-resolution geometry, baked detail and core glTF metallic-roughness shading. The existing body meshes and UV layouts supplied the unchanged torso bakes. The release retains a single skin-and-clothing primitive and adds one masked primitive only for the outer groom on uncovered heads. The eyes share the PBR atlas with the skin and have their own roughness region. The supplied expression library supports weighted poses for future animation work. Dialogue lip synchronization and artistic sign-off are pending.

The studio profile shows a darker patch of the existing torso bake immediately below the ear as the head turns. The matched images retain that transition. The custom groom reads as sculpted locks at inspection distance.

### Seat regression

The additional face join exposed a lifetime bug in the old generator. Its seat location referenced vertex coordinates stored in a Blender mesh that the join replaces. The generator now copies the location before joining meshes. It builds both aliases and mounted animation clips from this owned location. The structural check compares the two aliases in all LODs and verifies that the near contact point lies on the original rest mesh. A targeted mutation test covers a displaced alias and a pair displaced together.

The following scoped gates operate on the published near and distant models and the corresponding offline texture packs.

```sh
python3 tools/assets/cli.py validate human_base relic_scout frontier_soldier farmer_grower farmer_storekeeper farmer_carter
python3 -S tools/assets/world_surfaces/bake.py --check
(cd tools/assets && python3 -m unittest tests.test_glb.HumanoidSeatTests)
```

All six published records passed with zero findings. The six near models retained their original torso position/UV triangles, body texture pixels, 27-joint hierarchy and 16 clip names and durations. Every near seat and saddle alias lies within 0.00024 mm of its expected rest contact. The new mounted Scout tracks use the corrected contact. Both negative cases passed in the one scoped socket test. The offline mip integrity check accepted 71 GLBs, 69 packs and 239 texture chains.

| Character | Near triangles | Distant triangles |
| --- | ---: | ---: |
| `human_base` | 19,266 | 4,700 |
| `frontier_soldier` | 17,662 | 4,700 |
| `relic_scout` | 19,116 | 4,700 |
| `farmer_grower` | 17,662 | 4,700 |
| `farmer_storekeeper` | 19,114 | 4,700 |
| `farmer_carter` | 17,664 | 4,700 |
