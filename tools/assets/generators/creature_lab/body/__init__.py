"""Creature Lab anatomy: lab-only masses layered on the production paleo body.

`LabBody` subclasses `generators.paleo.flesh.Body` through `core.Core`, so every
production mass, ray-marching helper and feature is reused unchanged. The
feature groups add the anatomy the production family never needed: mammal
heads, paws and hooves, sabers and tusks (`heads`), glyptodont carapaces, tail
armor, spines and osteoderms (`armor`), pterosaur wings and sails, folded
plumage and large manual claws (`display`). A feature runs only when the
species names it in `features` and reads its numbers from the spec, so
`paleo/flesh.py` stays at its production state. Authoring space is the factory
standard: +Z up, -Y forward, +X the left side.
"""

from .armor import Armor
from .core import Core
from .display import Display
from .heads import Heads

# Run before the production masses so a clipped carapace never cuts the limbs.
PRE_FEATURES = ("carapace",)
# Run after them, in this order; later features may march against earlier ones.
POST_FEATURES = ("masses", "muzzle", "ears", "saber_teeth", "tusks", "jaw_flange", "proboscis", "long_trunk",
                 "head_shield",
                 "sail_crest", "beak_keel", "wing_fingers", "plumage", "hand_claws", "dorsal_spines",
                 "scatter_osteoderms", "shell_horns", "tail_rings", "tail_club", "tail_tuft")


class LabBody(Heads, Armor, Display, Core):
    """The production body plus the lab species' own anatomy."""

    def build(self):
        features = self.spec["features"]
        for name in PRE_FEATURES:
            if name in features:
                getattr(self, name)()
        super().build()
        for name in POST_FEATURES:
            if name in features:
                getattr(self, name)()
        return self.prims
