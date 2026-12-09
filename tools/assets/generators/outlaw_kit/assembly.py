"""Paint the outlaw atlas once, then mesh, dress and export every LOD of one outlaw design."""

from generators.ancestral_arena.assembly import build_kit

from . import atlas
from .catalog import DESIGNS, SPEC
from .models import MODELS


def build(recipe, out_dir=None):
    return build_kit(recipe, out_dir, DESIGNS, SPEC, MODELS, atlas.paint(), atlas.GLOWING,
                     "Outlaw organizations | timber, stone, iron and cloth trims", "outlaw")
