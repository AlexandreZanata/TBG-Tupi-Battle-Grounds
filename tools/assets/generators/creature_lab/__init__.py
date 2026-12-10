"""Creature Lab (Expansion 01): experimental species through the paleo pipeline.

Registration is additive and lab-only: the thirty specs are inserted into the
production paleo/family dicts at build time so `paleo.build` can find them,
and the lab's own anatomy and paint layers are plugged into that one build
process. Nothing here touches production assets, templates or the published
registry, and nothing is patched unless `register()` runs.
"""

from . import family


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
    if not getattr(paleo._landmarks, "creature_lab", False):
        base_landmarks = paleo._landmarks

        def landmarks(skeleton, body, spec, matrix, scale):
            marks = base_landmarks(skeleton, body, spec, matrix, scale)
            if spec.get("eye_surface"):
                marks["eyes"] = _eyes_on_surface(skeleton, body, spec, marks["eyes"], scale)
            return marks

        landmarks.creature_lab = True
        paleo._landmarks = landmarks


def _eyes_on_surface(skeleton, body, spec, eyes, scale):
    """Opt-in (`eye_surface=True`): move the painted eye out to the skin over a buried eyeball.

    On a deep, wide skull the wide blends of the skull masses swell the skin past the eyeball,
    so the eye paint (a sphere of `eye_radius` around the eyeball) never reaches the surface.
    March the field outward from the eyeball and shift the paint so the skin sits where an
    exposed eyeball's side would be (0.75 radius out).
    """
    import numpy as np

    from generators.sculpt import sdf

    radius, width = spec["head"]["eye_radius"], spec["head"]["width"]
    steps = np.linspace(0.0, radius * 8.0, 801)
    moved = []
    for sign, (center, pupil) in zip((1.0, -1.0), eyes):
        points = skeleton.eye + np.array((sign * width * 0.42, 0.0, 0.0)) + np.outer(steps * sign, (1.0, 0.0, 0.0))
        field = np.full(len(points), 0.05)
        for prim in body.prims:
            merge = sdf.smooth_subtract if prim.subtract else sdf.smooth_union
            field = merge(field, sdf.distance(prim, points), prim.k)
        shift = max(0.0, steps[int(np.argmax(field > 0.0))] - radius * 0.75) * scale * sign
        moved.append(((center[0] + shift, center[1], center[2]), (pupil[0] + shift, pupil[1], pupil[2])))
    return moved


def register():
    """Insert the lab species into the paleo pipeline dicts (idempotent)."""
    from generators import paleo_family
    from generators.paleo import variants
    from generators.paleo.species import SPECIES as paleo_species

    # The sculpt specs need numpy (Blender ships it); the factory's registry check imports
    # this package for its templates on a bare interpreter, so they load only when a build runs.
    from . import species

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
