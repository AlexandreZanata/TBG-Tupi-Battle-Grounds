# SR00 — Audit and baseline

**State** — Implemented.

## Dependencies

None. Reads the integration branch `phase/origins-game-base`.

## Owning module

Asset Factory (AF00–AF05 status), client prototype (Raptor Prototype 01), P13 evidence. SR phases refine these owners; they do not duplicate them.

## Objective

Record what exists before any Stylized Realism change so later phases compare against real files, not memory.

## Affected files

`docs/sr/STATUS.md`, `docs/sr/evidence/SR00-SR05.md`, `.local/evidence/SR/baseline/` (v1 GLB, provenance, registry revision 18), `tools/assets/previews/turnaround.py`.

## Work order

1. Inventory the pilot raptor (template, triangles, texture, rig, clips, bytes), the generator, registry, Asset Lab, prototype camera, forest, AOI and diagnostics.
2. Copy the published v1 GLB and its provenance out of the asset tree before it is replaced.
3. Render the v1 GLB with the shared turnaround tool: front, side, back, three-quarter, wireframe, close-up, feet, Walk and Attack frames.
4. Record the prototype HUD frame times from the RAPTOR-01 evidence as the runtime baseline; do not re-measure on a different scene.

## Tests and scoped verification

`git diff --check`. `sha256sum` of the copied baseline GLB equals the registry revision 18 entry. Follow the [validation policy](../../VALIDATION.md): minimal checks per front, the union at consolidation.

## Acceptance

Baseline renders exist at the same camera, light and resolution later used for v2; the inventory distinguishes implemented from planned.

## Evidence

`docs/sr/evidence/SR00-SR05.md` (SR00 section).
