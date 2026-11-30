# ADR-0013 — Asset Factory track and GLB delivery

**Status** — Accepted by owner instruction on 2026-11-30.

## Context

P03 defined an [asset pipeline](../ASSET-PIPELINE.md) in outline and left
presentation assets, importer choices and target evidence to P11. The
owner asked for a factory that lets agents produce, validate and integrate
3D assets with little human intervention, and then asked for its mandatory
steps up to the base of an asset laboratory to be implemented first.

## Decision

- Add the complementary track AF00 to AF11 beside P00 to P13. The
  [asset roadmap](../assets/ROADMAP.md) holds its order and gates, and the
  [asset status](../assets/STATUS.md) holds its handoffs. This extends the
  status and evidence locations of C026 for asset work only.
- Produce assets offline in Blender through its Python API in background
  mode. The game never runs Blender or Python. No paid generation service
  is used.
- Deliver GLB, glTF 2.0, as the initial final format. C022 treated glTF as
  a candidate that needs demonstrated compatibility. That demonstration
  exists for native Linux only, and Windows and desktop web stay pending.
- Publish through one declarative registry, `assets/registry.json`, which
  is the presentation manifest of C014. A new compatible asset needs a
  recipe and a registry entry and no Rust change.
- Create `crates/tbg-world-client` now with the asset registry and the
  Asset Lab only. P08 still owns synchronization and adds it to this
  crate. The crate has no dependency on the core or protocol packages yet.
- Govern the work with the [ART contracts](../assets/CONTRACTS.md).

## Consequences

- The client crate and its lockfile entries exist before P07 and P08 land.
  P07 adds the server member to the same manifest and lockfile, so that
  merge needs a manual resolution of both files.
- P13 expects five independently scoped packages. The client is one of
  them and no new package was added for assets.
- P11 can use approved assets when they exist and explicit placeholders
  otherwise. Missing art never blocks the multiplayer phases.
- The factory needs a Blender 4.5 LTS executable on the authoring host.
  CI does not run Blender. AF10 decides whether it should.
- The license of the Blender-side scripts is an open owner decision
  recorded in ART-014.
