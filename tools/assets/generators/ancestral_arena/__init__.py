"""Ancestral Arena coliseum kit (Seamless Frontier stage 2): monumental stone, bone and fire.

`plan` (pure Python) holds the coliseum geometry the layout helper shares; Blender-side
modules load lazily, so the factory and tests can import the catalog without Blender.
"""

from .catalog import DESIGNS, SPEC, TEMPLATE


def build(recipe, out_dir=None):
    from .assembly import build as _build

    return _build(recipe, out_dir)


BUILDERS = {TEMPLATE: build}
