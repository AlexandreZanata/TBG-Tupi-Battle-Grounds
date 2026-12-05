"""Triceratops "Guardiao da Fronteira" mount: the shared ornithischian mount build with this species' anatomy."""

from generators import herbivore_mount, triceratops_family

from .flesh import TriceratopsBody
from .forms import FORMS
from .strikes import STRIKES


def build(recipe, out_dir=None):
    return herbivore_mount.build(recipe, out_dir, triceratops_family, FORMS, TriceratopsBody, STRIKES)


BUILDERS = {triceratops_family.TEMPLATE: build}
