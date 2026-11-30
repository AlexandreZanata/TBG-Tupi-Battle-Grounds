# AF04 — Rigging and automatic weights

## Dependencies

AF03.

## Objective

Produce the skeleton and weights of `theropod_light_v1` from the same anatomy that built the mesh.

## Contracts

ART-005, ART-002 and ART-003.

## Affected files

`tools/assets/skeletons/`, `tools/assets/rigging/` and the theropod template.

## Work order

1. Build the armature from landmarks and fix the final joint list.
2. Assign weights by region and station with smooth interpolation, normalized, symmetric and at most four influences.
3. Build a Control Rig with leg IK and jaw, neck and tail controls, separate from the Game Rig.
4. Export deform joints only.
5. Add pose tests at the planned extremes.

## Tests and scoped verification

Run `python3 tools/assets/cli.py build <id>`, `validate <id>` and `preview <id>` for each affected asset, then the factory unit tests. Inspect the real renders. Capture the asset in the Asset Lab with `--capture` and `--report`. Check joint set, weights, symmetry and unweighted vertices. Render extreme poses.

## Acceptance

One generator rigs the three presets, structural checks pass and deformation is reviewed in real renders.

## Evidence

`docs/assets/evidence/AF04-RIGGING.md`.

## Limitations

Weight quality at shoulders, hips and tail base usually needs iteration. Blender automatic weights may assist but are not the only method.

## Next phase

AF05.
