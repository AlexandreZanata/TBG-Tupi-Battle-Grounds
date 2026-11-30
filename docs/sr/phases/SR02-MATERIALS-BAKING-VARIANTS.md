# SR02 — Materials, baking and variants

**State** — Implemented, owner choice pending.

## Dependencies

SR01.

## Owning module

AF05/ART-009 (materials), Asset Factory bake path. SR phases refine these owners; they do not duplicate them.

## Objective

Bake procedural scales, folds, markings, eyes, teeth and claws to light glTF textures and produce three proposals on one topology.

## Affected files

`tools/assets/generators/theropod_sr/{shading,uv}.py`, `tools/assets/generators/sculpt/bake.py`, `asset_source/creatures/raptor_forest{,_a,_c}.json`.

## Work order

1. Build the sculpt's procedural skin from recipe numbers only.
2. Seam UVs by anatomical region and bake normal, color, roughness and occlusion with a per-vertex cage.
3. Pack ORM (occlusion, roughness, metallic 0) at 512 px, color and normal at 1024 px, deterministic PNG.
4. Publish A (natural), B (`raptor_forest`, semi-realistic) and C (fantastic) with identical topology, rig and clips.

## Tests and scoped verification

Build and validate the three IDs; compare their triangle counts and joint lists (must be equal); inspect the extracted textures. Follow the [validation policy](../../VALIDATION.md): minimal checks per front, the union at consolidation.

## Acceptance

Three registry entries share runtime topology; each GLB ≤ 4 MiB; renders at identical camera, light, resolution and pose.

## Evidence

Variant renders and the texture sheet in the SR00–SR05 evidence.
