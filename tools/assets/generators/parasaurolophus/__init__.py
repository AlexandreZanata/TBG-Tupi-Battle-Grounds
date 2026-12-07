"""Parasaurolophus "Coroa Ancestral" mount: Creature Realism pipeline with species anatomy."""

from generators import parasaurolophus_family
from generators.creature_realism import parasaurolophus as realism_parasaurolophus


def build(recipe, out_dir=None):
    return realism_parasaurolophus.build(recipe, out_dir=out_dir)


BUILDERS = {parasaurolophus_family.TEMPLATE: build}
