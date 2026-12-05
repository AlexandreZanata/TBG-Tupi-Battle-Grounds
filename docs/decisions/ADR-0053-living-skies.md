# ADR-0053: Living Skies climate authority

- **Status:** Proposed for the Origins desktop milestone.
- **Numbering:** written as ADR-0043 on the Living Skies branch; renumbered when it joined the 0.9.1 main, where 0043 is the procedural audio pilot. Wire 1.26, server migration 0013, catalog revision 22, opcode 0x98.
- **Date:** 2026-12-04.
- **Extends:** [C004](../contracts/C004-simulation-and-time.md), [C007](../contracts/C007-wire-protocol.md), [C014](../contracts/C014-content-and-assets.md), [C015](../contracts/C015-persistence-and-migrations.md), [C022](../contracts/C022-rendering-and-presentation.md).

## Context

Origins has a procedural dome that reads the scene's directional light, regional profiles and a 2.4-second blend, offline capture presets, tiled cloud noise, fog, wind deformation, micro-habitats, shared water, and a client-owned fauna census and soundscape. The [environment overhaul](../evidence/ORIGINS-ENVIRONMENT-OVERHAUL.md#sky-clouds-and-regional-atmosphere-env04env06) documents the static presets and poor night legibility. The active authority already owns the world catalog, initial database hydration, bounded transport and ordered region handoffs.

## Decision

- Extend the gameplay catalog with one versioned world climate definition and logical coordinates for all four regions. The catalog uses the same digest and packaging as the rest of Origins. Keep the deterministic sampler in `tbg-world-core` and pass both elapsed real time and virtual clock time explicitly.
- Add one PostgreSQL climate record per world in server migration 0013. Generate the seed through the existing system entropy API on first offline provisioning. Startup reads the row under world authority. An offline catalog change that adjusts day duration reanchors virtual time with the previous duration before installing the new rate.
- Sample regional forecasts on a separate deadline in the existing owner task. Use bounded latest-value slots and the established region barrier for publication. Wire 1.26 (opcode 0x98) adds server-only `ClimateSync` and requires matching versions and the admitted catalog digest.
- Keep the client sampler separate from entity playback. Presentation stages consume virtual time and weather from it, with the same native implementation on Linux and Windows. Validate each platform independently.

The [Living Skies contract](../contracts/C029-living-skies.md) defines the invariants. The [phase roadmap](../climate/ROADMAP.md) records evidence gates and outstanding presentation work.
