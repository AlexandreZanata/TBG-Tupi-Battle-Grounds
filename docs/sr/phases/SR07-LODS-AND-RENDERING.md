# SR07 — LODs and rendering

**State** — Planned. Visibility ranges already hide grass beyond 42 m and ferns beyond 60 m in the prototype.

## Dependencies

SR02, SR05, AF08.

## Owning module

AF08 (LOD generation), ART-010, C022. SR phases refine these owners; they do not duplicate them.

## Objective

LOD 1–3 for the raptor and the forest kit, distance selection with hysteresis, and measured rendering optimizations.

## Affected files

`tools/assets/lod/` (planned), registry writer, `assets/instance.rs` LOD selection.

## Work order

1. Decimate LOD 1–3 from LOD 0 keeping UVs, weights, pivot and joints; reduce textures per LOD.
2. Measure the 4 MiB asset budget with per-LOD textures; propose shared textures if it fails.
3. Select LOD by camera distance with a 2 m hysteresis without restarting clips or dropping attachments.
4. Measure instancing, visibility ranges, shadow distance and texture compression before adopting them.

## Tests and scoped verification

Factory validation per LOD; Asset Lab captures at 1, 10 and 50 instances. Follow the [validation policy](../../VALIDATION.md): minimal checks per front, the union at consolidation.

## Acceptance

Proposed ceilings: raptor 8,000/4,000/1,500/400; tree 2,000/800/200/billboard; rock 300/150/60/20; small vegetation 120/60/20/hidden.

## Evidence

LOD silhouettes and measurements.
