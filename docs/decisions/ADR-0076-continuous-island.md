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

The Sawmill, Basalt Quarry, Highlands Mine, and new Vinewood Field Post
use the authoritative personal vault and local supply stock. The new post
offers a limited merchant and vault on a protected trail approach.

This record updates the travel portions of ADR-0061, ADR-0065 and ADR-0070.
The region and gateway catalogs in revision 35 are the authored source for
the new layout. The earlier expansion and arena generators describe and
regenerate their historical layouts.
