# ADR-0054: Lunar Frontier night and expedition lights

- **Status** — Proposed, with native implementation and validation tracked by phase.
- **Date** — 2026-12-04.
- **Extends** — [ADR-0053](ADR-0053-living-skies.md), [C029](../contracts/C029-living-skies.md), [C022](../contracts/C022-rendering-and-presentation.md) and [C016](../contracts/C016-inventory-and-economy.md).

## Context

Living Skies already projects the same durable clock into every region and renders a moving moon. Its phase starts at a fixed point, the sky uses a simple disk, and the moon can illuminate geometry without casting its own shadows. Water still reflects a fixed solar direction. Explorer City already has authored lamps, braziers, streets and hearths. The live game already has individual item instances, equipment slots, a transactional forge and a bounded audio mixer.

## Decision

- Derive the public lunar phase offset from the persisted world seed and the celestial RNG domain. Advance it with the existing absolute virtual clock, with a default eight-day cycle. The seed stays private. The derivation works across restarts and requires no new database column.
- Wire 1.26 carries the offset in every `ClimateSync`. Catalog revision 22 authors orbital inclination and Lunar illuminance and shadow thresholds. Use the existing offline catalog rebind on initialized worlds.
- Maintain separate solar and lunar directions. The shared sky and analytical water use those directions. The existing directional light hands off the role of primary shadow caster as the sun sets and the moon contributes. The night ambient floor is independent of moon phase.
- Exterior fire emits a shared effect and competes for a quality-budgeted pool of point lights. Static city sources follow the local view of the authoritative clock and weather. They remain presentation features with zero gameplay effect or server entities.
- Portable equipment will use existing item instances, bag slots, equipment slots and forge transactions. A fuel anchor extends an individual instance. Campfire placement and public presentation are separate authority operations under [C030](../contracts/C030-lunar-frontier.md).

The [Lunar Frontier track](../climate/LUNAR-FRONTIER.md) records what each stage requires and what was exercised on native targets.
