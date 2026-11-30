# AF03 — Parametric theropod generator

## Dependencies

AF02. A permanent Blender 4.5 LTS installation is strongly preferred.

## Objective

Build the first anatomical generator, `theropod_light_v1`, and a stylized raptor as its canonical model.

## Contracts

ART-001, ART-002, ART-003, ART-009 and ART-013.

## Affected files

`tools/assets/generators/theropod/`, `tools/assets/topology/`, `tools/assets/materials/`, `asset_source/creatures/`, `assets/creatures/` and `factory/templates.py`.

## Work order

1. Define landmarks and chains for head, jaw, neck, torso, pelvis, tail, legs, feet, toes and arms.
2. Loft planned quad topology with BMesh from cross-sections, with loops at every joint. Do not ship overlapping primitives or a remesh.
3. Add eyes, teeth and claws as separate shells in the body primitive.
4. Lay out UVs once for the family and bake the declared patterns.
5. Declare parameter ranges and create balanced, agile and robust presets.
6. Add the topology signature, joint loop and UV overlap checks to the validator.
7. Write `BLENDER-DEVELOPMENT.md` from what the template needed.

## Tests and scoped verification

Run `python3 tools/assets/cli.py build <id>`, `validate <id>` and `preview <id>` for each affected asset, then the factory unit tests. Inspect the real renders. Capture the asset in the Asset Lab with `--capture` and `--report`. The three presets must share one topology signature.

## Acceptance

Three variations come from the same generator with consistent anatomy and valid meshes, and no script is written per species. Only the canonical raptor needs the first artistic gate, which the owner signs off.

## Evidence

`docs/assets/evidence/AF03-THEROPOD.md` with renders, metrics and the review record.

## Limitations

Organic quality from a procedural loft is unproven. Expect several generator iterations after real renders.

## Next phase

AF04.
