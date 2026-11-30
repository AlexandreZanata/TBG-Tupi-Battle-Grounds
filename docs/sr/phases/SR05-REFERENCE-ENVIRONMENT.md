# SR05 — Modular reference environment (Ancestral Forest)

**State** — Implemented on Linux; Windows and web pending.

## Dependencies

SR02 bake path, SR04.

## Owning module

Client prototype forest, Asset Factory environment templates, C014 registry. SR phases refine these owners; they do not duplicate them.

## Objective

A small playable forest region that reads as natural terrain, built from registry models and a declarative layout.

## Affected files

`tools/assets/generators/forest_kit/`, `asset_source/environment/*.json`, `content/prototype/ancestral_forest.json` (layout v2), `prototype/forest.rs`, `prototype/forest/terrain.rs`.

## Work order

1. Sculpt and bake trees with plank buttresses, faceted rocks, logs and shrubs; build ferns and grass as colored blades.
2. Spawn every prop by registry ID from the layout; collision radii stay in the layout.
3. Generate the ground as 24 m chunks with relief, a worn trail, a trampled training clearing, leaf litter and slope rock.
4. Seeded scatter: groves, a boundary ring of trees, ground cover, pebbles and logs, kept off the trail and clearing.
5. One shadow cascade (WebGL2 parity), haze, warm key light and cool ambient.

## Tests and scoped verification

`cargo test -p tbg-world-client --lib prototype::forest` (queued); factory build and validate of each kit asset; Linux captures before and after. Follow the [validation policy](../../VALIDATION.md): minimal checks per front, the union at consolidation.

## Acceptance

No flat empty arena, no grid-regular repeats, props seated on the ground, training area clear.

## Evidence

Environment before/after captures in the SR00–SR05 evidence.
