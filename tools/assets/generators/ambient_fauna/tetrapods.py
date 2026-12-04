"""Builders for the small ground fauna (ENV12): Eomaia, Yabeinosaurus and Callobatrachus."""

import bpy

from generators.ambient_fauna_family import CALLOBATRACHUS_PARENTS, EOMAIA_PARENTS, YABEINOSAURUS_PARENTS

from . import assemble, rig, tetrapod, tetrapod_paint
from .tetrapod_motion import LIBRARIES
from .tetrapod_species import SPECIES

ATLAS_SIZES = (512, 256)


def _build(key, parents, recipe, out_dir):
    sp = SPECIES[key]
    scale = recipe["sections"]["anatomy"]["length_m"] / sp["length_m"]
    rest = tetrapod.bones(sp, parents)
    rest_scaled = {name: (head * scale, tail * scale) for name, (head, tail) in rest.items()}
    root = bpy.data.objects.new("asset_root", None)
    bpy.context.collection.objects.link(root)
    armature = rig.create(root, rest_scaled, parents, sp["label"])
    library = LIBRARIES[key](sp, rest_scaled, scale, parents, key)
    rig.bake(armature, rest_scaled, library.clips(), sp["fps"])
    levels = [assemble.Level(tetrapod.parts(sp, rest, lod), size, tetrapod_paint.layout(),
                             tetrapod_paint.painters(sp, recipe["seed"]), scale=scale)
              for lod, size in enumerate(ATLAS_SIZES)]
    return assemble.export_levels(armature, levels, out_dir, sp["label"])


def build_eomaia(recipe, out_dir=None):
    return _build("eomaia", EOMAIA_PARENTS, recipe, out_dir)


def build_yabeinosaurus(recipe, out_dir=None):
    return _build("yabeinosaurus", YABEINOSAURUS_PARENTS, recipe, out_dir)


def build_callobatrachus(recipe, out_dir=None):
    return _build("callobatrachus", CALLOBATRACHUS_PARENTS, recipe, out_dir)
