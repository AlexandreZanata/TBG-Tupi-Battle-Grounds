"""Creature Lab species table: the façade over the per-family spec modules.

`SPECIES[key]` is one anatomical spec in the production paleo shape
(`generators.paleo.species`), ordered as `family.ALL_KEYS`. The numbers live in
`creature_lab/specs/`; documented traits versus artistic interpretation are
separated in `docs/creature_lab/SPECIES.md`. A tail's segment count is its
joint count and must match `family.SPECIES[key]["tail"]`.
"""

from .specs import ancients, glyptodonts, herbivores, mammals, megafauna, reptiles, theropods

SPECIES = {}
for _module in (theropods, herbivores, mammals, glyptodonts, reptiles, megafauna, ancients):
    SPECIES.update(_module.SPECIES)
