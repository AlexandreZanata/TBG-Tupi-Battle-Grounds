"""Outlaw organization kits (Seamless Frontier stage 2): forts, camps and ruins of Bandit City.

Blender-side modules load lazily, so the factory and tests import the catalog without Blender.
"""

from .catalog import DESIGNS, ORGS, SPEC, TEMPLATE


def build(recipe, out_dir=None):
    from .assembly import build as _build

    return _build(recipe, out_dir)


BUILDERS = {TEMPLATE: build}
