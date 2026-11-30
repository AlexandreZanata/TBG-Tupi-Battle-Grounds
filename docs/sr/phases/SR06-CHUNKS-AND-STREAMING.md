# SR06 — Chunks and asset loading

**State** — Groundwork only: ground is chunked at 24 m; streaming is planned.

## Dependencies

SR05.

## Owning module

Client presentation; C005 regions stay authoritative for navigation. SR phases refine these owners; they do not duplicate them.

## Objective

Load and unload graphic chunks around the player with bounded preload and hysteresis, without touching authoritative collision or navigation.

## Affected files

`prototype/forest/terrain.rs` (chunks exist), a planned `prototype/forest/streaming.rs`, layout schema.

## Work order

1. Split the layout into chunk records: terrain parameters, static props, decorative cover, colliders, spawns and passages, each with stable IDs.
2. Keep a resident set within N chunks of the focus, load at R and unload at R + hysteresis.
3. Cap concurrent asset loads; release unused models through the registry catalog.
4. Never unload collision or navigation data with its mesh.

## Tests and scoped verification

Unit tests for the resident-set function and hysteresis; Asset Lab trace of loads and unloads on a scripted path. Follow the [validation policy](../../VALIDATION.md): minimal checks per front, the union at consolidation.

## Acceptance

Walking the trail keeps frame time inside the C022 scene budget with no visible pop inside the haze distance.

## Evidence

Load trace and frame-time capture.
