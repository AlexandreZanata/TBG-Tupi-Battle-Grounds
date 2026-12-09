"""Builders for the ambient birds: Confuciusornis, Ichthyornis and Eoenantiornis (ENV11) and the far-biome
Argentavis (Seamless Frontier)."""

import bpy

from generators.ambient_fauna_family import (ARGENTAVIS_PARENTS, CONFUCIUSORNIS_PARENTS, EOENANTIORNIS_PARENTS,
                                             ICHTHYORNIS_PARENTS)

from . import assemble, bird, bird_motion, bird_paint, rig
from .bird_species import SPECIES

ATLAS_SIZES = (512, 256)


def _build(key, parents, recipe, out_dir):
    sp = SPECIES[key]
    scale = recipe["sections"]["anatomy"]["wingspan_m"] / sp["wingspan_m"]
    rest = bird.bones(sp, parents)
    rest_scaled = {name: (head * scale, tail * scale) for name, (head, tail) in rest.items()}
    root = bpy.data.objects.new("asset_root", None)
    bpy.context.collection.objects.link(root)
    armature = rig.create(root, rest_scaled, parents, sp["label"])
    library = bird_motion.Library(sp, rest_scaled, scale, parents, key)
    moving = ("pelvis",) + tuple(name for name in parents if name.startswith("secondaries_"))
    rig.bake(armature, rest_scaled, library.clips(), sp["fps"], moving=moving)
    streamers = bool(sp["streamers"])
    levels = [assemble.Level(bird.parts(sp, rest, parents, lod), size, bird_paint.layout(streamers),
                             bird_paint.painters(sp, recipe["seed"], streamers), alpha_cutoff=0.5, scale=scale)
              for lod, size in enumerate(sp.get("atlas", ATLAS_SIZES))]
    return assemble.export_levels(armature, levels, out_dir, sp["label"])


def build_confuciusornis(recipe, out_dir=None):
    return _build("confuciusornis", CONFUCIUSORNIS_PARENTS, recipe, out_dir)


def build_ichthyornis(recipe, out_dir=None):
    return _build("ichthyornis", ICHTHYORNIS_PARENTS, recipe, out_dir)


def build_eoenantiornis(recipe, out_dir=None):
    return _build("eoenantiornis", EOENANTIORNIS_PARENTS, recipe, out_dir)


def build_argentavis(recipe, out_dir=None):
    return _build("argentavis", ARGENTAVIS_PARENTS, recipe, out_dir)
