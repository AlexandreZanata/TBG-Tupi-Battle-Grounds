# AF08 — LODs and optimization

## Dependencies

AF05 and AF01.

## Objective

Generate LOD 0 to 2 for bodies and equipment and measure what each optimization really costs or saves.

## Contracts

ART-010, ART-003, ART-009 and C022.

## Affected files

`tools/assets/lod/`, `tools/assets/textures/`, the registry writer and the client LOD selection.

## Work order

1. Simplify while keeping silhouette, joint loops, weights and sockets.
2. Bake textures and test shared palettes.
3. Test on the pinned engine whether LOD files can share clips and textures. If not, record the size cost of separate files.
4. Add deterministic LOD selection with hysteresis and on-demand loading.
5. Evaluate reduced animation rates, instancing and compression only with measurements on all three targets.
6. Write measured numbers to `PERFORMANCE-BUDGET.md`.

## Tests and scoped verification

Run `python3 tools/assets/cli.py build <id>`, `validate <id>` and `preview <id>` for each affected asset, then the factory unit tests. Inspect the real renders. Capture the asset in the Asset Lab with `--capture` and `--report`. Compare LOD silhouettes in renders. Measure in the Asset Lab at 1, 10 and 50 instances.

## Acceptance

LOD 0, 1 and 2 pass structurally and visually, play their clips and keep their sockets.

## Evidence

`docs/assets/evidence/AF08-LODS.md`.

## Limitations

LOD 3 stays planned. Crowd claims need their own authorized scenarios.

## Next phase

AF10 completion, then AF11.
