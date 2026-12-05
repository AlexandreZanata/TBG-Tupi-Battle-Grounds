"""Parasaurolophus "Coroa Ancestral" mount: the shared ornithischian mount build with this species' anatomy."""

from generators import herbivore_mount, parasaurolophus_family

from .flesh import ParasaurolophusBody
from .forms import FORMS
from .strikes import STRIKES


def build(recipe, out_dir=None):
    return herbivore_mount.build(recipe, out_dir, parasaurolophus_family, FORMS, ParasaurolophusBody, STRIKES)


BUILDERS = {parasaurolophus_family.TEMPLATE: build}
