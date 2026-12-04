# C030 — Lunar Frontier

**Status** — Lunar and civic presentation implementation. Portable equipment authority is proposed.

**Owner** — Origins world authority, economy and desktop presentation maintainers.

| Stable ID | Requirement |
| --- | --- |
| `C030-I01` | Derive a stable lunar offset from the durable celestial RNG domain. Phase is a bounded projection of absolute virtual time, lunar period and that offset. Clients in the same world observe the same cycle after transfer, reconnect and restart. |
| `C030-I02` | Lunar direction drives the disk, the direct lighting and water glints. Lunar illumination accounts for phase, elevation and atmospheric transmission. It is zero below the horizon and at new moon. One celestial source casts shadows at a time. |
| `C030-I03` | Civic fire sources follow world dusk, dawn and weather, with deterministic local variation. One player-independent scene presentation owns its bounded emitter pool. Graphic profiles can vary effect cost while the lunar clock and environmental conditions remain the same. |
| `C030-I04` | Proposed portable lights use one durable item instance backed by the existing public catalog and canonical location. The server enforces ownership, slot occupancy, revisions, available fuel and real elapsed time. The client projects state and sends an intention to change it. |
| `C030-I05` | Proposed campfires consume materials transactionally, validate region, reach, occupancy and placement, and expire on the real-time clock through downtime. AOI carries the resulting state. Campfires grant ambient light during this milestone. |
| `C030-I06` | Linux and Windows share sky, water, minimap readouts, civic light selection and fire timing. F10 still hides the interface and preserves the current scene lighting. |

The [track](../climate/LUNAR-FRONTIER.md) separates design, implemented paths and measured acceptance. [C029](C029-living-skies.md) continues to govern world time and weather. [C007](C007-wire-protocol.md) governs exact frame compatibility. [C016](C016-inventory-and-economy.md) governs item ownership and transactions.
