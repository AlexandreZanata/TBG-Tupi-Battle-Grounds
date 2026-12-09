"""Creature Lab (Expansion 01): experimental species through the paleo pipeline.

Registration is additive and lab-only: the thirty specs are inserted into the
production paleo/family dicts at build time so `paleo.build` can find them,
and the lab's own anatomy and paint layers are plugged into that one build
process. Nothing here touches production assets, templates or the published
registry, and nothing is patched unless `register()` runs.
"""

from . import family, species


def _plug_lab_layers():
    """Point this process's paleo build at the lab body, mass clipping and paint masks.

    `paleo.build` looks up `Body`, `sdf.distance` and `shading.paint_cover` when it runs, so the
    lab swaps them here instead of editing the production modules:
    - `LabBody` adds the lab-only anatomy (`body/`) on top of the production masses.
    - A mass tagged `clip_below` exists only above that height (a glyptodont dome has no lower half).
    - The lab masks (`hide.paint`) are painted beside the production cover weights.
    """
    import numpy as np

    from generators import paleo
    from generators.paleo import shading
    from generators.sculpt import sdf

    from . import body, hide

    paleo.Body = body.LabBody
    if not getattr(sdf.distance, "creature_lab", False):
        base_distance = sdf.distance

        def distance(prim, points):
            value = base_distance(prim, points)
            clip = prim.tags.get("clip_below")
            return value if clip is None else np.maximum(value, clip - points[..., 2])

        distance.creature_lab = True
        sdf.distance = distance
    if not getattr(shading.paint_cover, "creature_lab", False):
        base_paint = shading.paint_cover

        def paint_cover(mesh, prims, sharpness):
            base_paint(mesh, prims, sharpness)
            hide.paint(mesh, prims, sharpness)

        paint_cover.creature_lab = True
        shading.paint_cover = paint_cover


def register():
    """Insert the lab species into the paleo pipeline dicts (idempotent)."""
    from generators import paleo_family
    from generators.paleo import variants
    from generators.paleo.species import SPECIES as paleo_species

    # paleo.build reads clip sets from paleo_family.CORE_CLIPS; the lab adds
    # its Rest clip there for this (already isolated) build process only.
    paleo_family.CORE_CLIPS.setdefault("rest", "Rest")
    for key in family.ALL_KEYS:
        paleo_species[key] = species.SPECIES[key]
        paleo_family.SPECIES[key] = family.SPECIES[key]
        paleo_family.PALETTES[key] = family.PALETTES[key]
        paleo_family.LENGTHS[key] = (family.LENGTHS[key], family.LENGTHS[key], family.LENGTHS[key])
        variants.PALETTES[key] = family.variant_palettes(key)
    _plug_lab_layers()
    return species.SPECIES


def build(key, out_dir):
    """Build one lab species GLB series (lod0-lod2) into `out_dir` via paleo."""
    register()
    from generators import paleo

    return paleo.build(family.recipe_for(key), out_dir=out_dir)


def build_recipe(recipe, out_dir=None):
    """Asset Factory builder: one resolved recipe through the paleo pipeline with the lab layers."""
    register()
    from generators import paleo

    return paleo.build(recipe, out_dir=out_dir)


# Fixed dispatch for `generators/blender_entry.py`; registration happens only when one is built.
BUILDERS = {family.template_name(key): build_recipe for key in family.ALL_KEYS}
