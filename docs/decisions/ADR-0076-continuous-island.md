# ADR-0076: Walking routes and the island atlas

**Date** — 2026-12-10
**Status** — Owner direction accepted for local implementation. Candidate layout.
**Contracts** — C005-I02/I06, C015, C016, C017, C022.
**Catalog revision** — 35.

The owner requested walking routes, monumental trail gates, supply stops, and
one draggable island atlas. The capital has two portal entrances on opposite
sides. Its western portal reaches the existing Ancestral Arena coliseum.
Its eastern portal is an optional shortcut to the Frozen Desert. The Frozen
Desert is also accessible on foot. The two destinations return to the capital
through their respective portal. The arena keeps its ADR-0070 duel authority.

Every other route is an ordinary road through a biome gate. The forest chain
loops back through the Scorched Badlands, Bandit City, the Ancient Highlands,
and the River Basin. Side roads extend into both deserts. Existing region
identities and region-local coordinates remain the keys for durable placement.
Global origins place neighboring atlas tiles on their shared edge. Server
handoff still owns admission, movement and destination placement. Road
crossings preserve facing and use no portal effects. Atlas walking itineraries
exclude portal links. An explicit portal marker can select that crossing.

The full atlas has one north-up viewport, drag, zoom, and a recenter command.
It paints explored terrain from the existing per-character ADR-0064 survey.
Regional map art is cached lazily. The minimap follows the current character.

The owner requested double the discovery area and point-to-point travel over
revealed ground. ADR-0064's stamped radius increases from 20 m to 28.28 m,
which approximately doubles the nominal circle area. The existing cell size
and saved survey bits carry forward. Grid granularity and region edges affect
the number of newly revealed cells. Clicking surveyed ground keeps the actual
map position, including on the discovered side of a shared edge. Clicking a
landmark icon still selects that landmark. Dragging and the atlas arrows pan
the map, and closing it keeps a chosen route active.

The Sawmill, Basalt Quarry, Highlands Mine, and new Vinewood Field Post
use the authoritative personal vault and local supply stock. The new post
offers a limited merchant and vault on a protected trail approach.

The owner identified both Explorer City road gates for continuous traversal.
The east road joins Outer Forest at world X=100 m and the west road joins
Beginners' City at X=-80 m. A step through either seam keeps its world
position and heading while the receiving region obtains authority. The same
scene presents the neighboring ground before and after the boundary. The
gates are decorative structures with clear openings for the largest mounted
explorer. The two city portals still use their existing transport behavior.

This record updates the travel portions of ADR-0061, ADR-0065 and ADR-0070.
The region and gateway catalogs in revision 35 introduced the atlas layout. Revision 36 removes
the old west gate posts and their collision blocks to open the widened lane. The earlier expansion and arena generators describe and
regenerate their historical layouts.
