"""An opt-in human_base pilot: joint-owned volumes, anatomically placed rings, and one baked draw primitive."""

import numpy as np

from generators.sculpt import skinning

from . import boots, face, field_hat, garments, hair, hands
from .fitting import Field
from .patches import Patches
from .. import wardrobe
from ..anatomy import body
from ..skeleton import bones


def geometry(anatomy, detail=1, outfit=0, prims=()):
    """Articulated patches; garments and boots are fitted to the sculpted `prims` and share their skin."""
    style = int(anatomy["survivor"]) - 1
    patch = Patches(detail)
    field = Field(prims)
    # Tunic edges follow the anatomy itself, under any braid, apron strap or other outfit gear.
    anatomy_field = Field(body(anatomy["muscularity"]))
    rest = bones()

    def skin(points):
        return skinning.skin(np.array([tuple(point) for point in points]), prims, rest)

    face.details(patch, anatomy)
    hair.build(patch, anatomy, style, outfit)
    hands.build_all(patch)
    boots.build(patch, field, skin)
    garments.build(patch, style, outfit, field, skin, anatomy_field)
    if outfit == 3:
        field_hat.build(patch)
    elif outfit == 5:
        field_hat.driver_cap(patch)
    patch.close_boundaries()
    return patch


def masses(appearance, anatomy):
    """The pilot's anatomical body and the outfit's sculpted gear."""
    return body(anatomy["muscularity"]) + wardrobe.masses(int(appearance["outfit"]), tailored=True)
