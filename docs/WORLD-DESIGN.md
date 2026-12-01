# TBG Origins world design

## One logical world

The foundation contains two named regions in one persistent logical world. Region owners constrain simulation and visibility. Player identity remains the same during region change or reconnect.

```text
Capital safe arrival and return pad
     |  forest passage
     v
Outer forest arrival pad -> creature home area
     |
     +-- return passage -> Capital
```

The checked [gameplay catalog](../content/catalog.json) defines the two region keys and the verified passage pair. The table describes their intended reading during play.

| Region key | Role | Minimum landmarks and interactions |
| --- | --- | --- |
| `capital` | Entry and return hub | One clear arrival pad, a walkable center, readable boundaries, and one outbound gate. Keep the immediate arrival area clear of combat and intersecting obstacles. |
| `outer-forest` | Exterior exploration and initial PvE | A safe arrival pad, a clear route past canopy, rocks or waterways, one initial creature home area, and a direct return route to the capital. Obstacles create readable detours. |

A mounted character can move along the authored route in both directions. The first target inhabits the forest and can return to its defined home when it disengages. The initial mount and creature have distinct silhouettes. The [creature](contracts/C013-creatures-and-ai.md), [combat](contracts/C012-combat-and-life-cycle.md), and [reward](contracts/C016-inventory-and-economy.md) contracts define the preview rules. Final visual choices remain in the presentation phase.

## Navigation and content

Treat visible geography and authored navigation as related layers with separate responsibilities. Landmarks and silhouettes communicate passable approaches and boundaries. Server bounds, obstacle volumes, passage triggers and spawn pads determine valid movement and transfer. The authoritative region plane uses the coordinate conventions in [C004](contracts/C004-simulation-and-time.md). Rendering depicts elevation and vegetation above the simulation plane.

The authored content keys are stable within the pinned catalog revision. Region definitions need validated bounds, obstacles and spawn pads at both ends of each passage. Keep a return route even when destination admission temporarily fails. The first playable map can use greybox shapes. World scale, content density, final art, navmesh choice and future region hibernation require later evidence.

See [C005](contracts/C005-regions-and-navigation.md) for spatial and transfer eligibility, [C014](contracts/C014-content-and-assets.md) for content format and provenance, and [C022](contracts/C022-rendering-and-presentation.md) for presentation and desktop parity.

## Capybara Meadow (ADR-0024)

The Outer Forest's southeast holds the first farm: a 16 m meadow around the
`capybara-meadow` herd pad and a pond to its south. The pond is an authored
obstacle, drawn as water. A worn trail links the arrival pad to the passage,
the creature's home and the meadow. Online regions are dressed with the
Ancestral Forest kit: rocks, trees and logs only stand on obstacles or in the
forest wall outside the walkable bounds, and low grass and ferns grow where
characters walk.
