# SR01 — Raptor anatomy and refinement

**State** — Implemented, owner visual review pending.

## Dependencies

SR00.

## Owning module

AF03/AF04 (theropod generator, Game Rig). Template `theropod_light_pilot_v2`, ADR-0022. SR phases refine these owners; they do not duplicate them.

## Objective

Replace the primitive loft with an anatomical sculpt of the same pilot, keeping joint names, clip contract and asset ID.

## Affected files

`tools/assets/generators/theropod_sr/{skeleton,flesh,keratin,weights,rig}.py`, `tools/assets/generators/sculpt/{sdf,surface}.py`, `tools/assets/factory/templates.py`, `asset_source/creatures/raptor_forest.json`, `docs/sr/ANATOMY.md`.

## Work order

1. Author the rest skeleton from dromaeosaurid proportions with the v1 joint hierarchy.
2. Author named muscle masses as signed-distance primitives with joint and group ownership.
3. Polygonize with OpenVDB, decimate the canonical field symmetrically to the runtime budget, add claw and tooth shells.
4. Weight by mass ownership, split the head and jaw on the lip line, keep keratin rigid.
5. Version the template and document the stylization separately from the references.

## Tests and scoped verification

`python3 tools/assets/cli.py build raptor_forest` and `validate raptor_forest` pass every structural check; the turnaround renders show no inverted or detached parts. Follow the [validation policy](../../VALIDATION.md): minimal checks per front, the union at consolidation.

## Acceptance

LOD 0 ≤ 8,000 triangles, one primitive, 28 joints, ≤ 4 influences, closed shells, Idle/Walk/Attack present; owner review pending.

## Evidence

SR00–SR05 evidence, SR01 section, before/after renders.
