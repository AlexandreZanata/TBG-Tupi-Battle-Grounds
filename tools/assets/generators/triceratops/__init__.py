"""Triceratops "Guardiao da Fronteira" mount: Creature Realism pipeline with species anatomy."""

from generators import triceratops_family
from generators.creature_realism import triceratops as realism_triceratops


def build(recipe, out_dir=None):
    return realism_triceratops.build(recipe, out_dir=out_dir)


BUILDERS = {triceratops_family.TEMPLATE: build}
