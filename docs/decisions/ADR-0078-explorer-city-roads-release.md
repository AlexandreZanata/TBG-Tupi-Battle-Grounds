# ADR-0078 — Explorer City road gates release

**Date** — 2026-12-10
**Status** — The owner authorized the prerelease and a public rollout after
validation, a verified backup, and the natural departure of active players.

## Context

Gameplay catalog revision 36 opens continuous road crossings between
Explorer City and Outer Forest at world X = 100 m and between Explorer City
and Beginners' City at X = −80 m. The transfer keeps the same world
position and heading. The physical entrances leave clearance for the
Brontosaurus with its saddle and rider. The atlas increases the discovery
radius from 20 m to 28.28 m, preserving stored exploration and accepting
travel orders for specific revealed points.

The desktop change also addresses the viewport and HUD when switching
between Ultra and Low, limits foliage spawn work per frame, and clears
Bira's ambient caption when its display time expires. The local Linux road
and model observations are recorded separately from package verification.

## Decision

- Build `origins-v0.9.6.3.1` from the reviewed candidate commit via the
  tag-triggered draft workflow. Verify the native archives and checksums
  before exposing the preview. Use the dedicated binary from the same
  workflow run with its matching catalog for isolated tests.
- Rehearse the revision 35 to 36 rebind on an isolated PostgreSQL copy
  restored from the current public backup. Verify the region keys, saved
  positions and catalog digest, and confirm admission after restarting on
  the matching release. The old west gate obstacles are removed and all
  previously valid placements carry forward. A character may subsequently
  save on an exact boundary that the revision 35 authority considers
  closed.
- After the preview and restored-copy rehearsal pass, announce `0.9.6.3`
  on the first-parent `main` integration commit. Use the incompatible
  catalog rollout. Wait for the existing players to leave, seal admissions,
  and verify a fresh backup before the database change. Verify the active
  version, edge, account adapter and matching gameplay catalog before
  publishing the ready receipt. The stable updater and public download
  manifest follow the receipt.

## Native GPU upload budget

The `0.9.6.3.1` preview passed road, atlas, settings-transition and caption
checks. Additional cold starts in High reproduced a Vulkan allocation
failure on the reference RTX 4060 Laptop with other GPU applications
resident. The `0.9.6.3` main workflow was stopped before publishing a
release or changing the public authority.

An isolated run with Bevy's 24 MiB per-frame upload allowance reached and
kept the world open in High. The two runs without the allowance terminated
on allocation failure. The third run started with more memory already in
use. This is evidence for limiting startup upload bursts and leaves the
minimum free-VRAM requirement open. The allowance keeps authored texture
resolution and geometry and uses Bevy's soft limit for indivisible assets.
The world server keeps protocol 1.34 and catalog revision 36. Use the same
backup, playback and readiness gates for `0.9.6.4.1` and stable `0.9.6.4`.

[Island design](ADR-0076-continuous-island.md) ·
[Linux gate and atlas observations](../evidence/ORIGINS-CITY-ROAD-GATES.md) ·
[Release watcher](../../ops/origins/RELEASE-PULL.md)
