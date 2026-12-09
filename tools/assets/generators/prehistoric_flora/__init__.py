"""ENV08 prehistoric plant families: Blender builders that export lod0..lod2 themselves.

Each builder is called as `build(recipe, out_dir=Path)`, writes `lod0.glb` (and further
levels) into `out_dir` and returns the export settings it applied.
"""

from generators.prehistoric_flora_family import template_name

from . import archaefructus, brachyphyllum, cladophlebis, equisetites, ginkgoites, lycopodites, nilssonia, tempskya, weichselia, williamsonia
from . import cycadeoidea, deadfall, ephedra, frostheath, pityophyllum, sabalites, snag, stands, thornbush, tussock
from .build import builder

FAMILY_MODULES = {"brachyphyllum": brachyphyllum, "ginkgoites": ginkgoites, "nilssonia": nilssonia,
                  "williamsonia": williamsonia, "tempskya": tempskya,
                  "weichselia": weichselia, "equisetites": equisetites,
                  "cladophlebis": cladophlebis, "lycopodites": lycopodites, "archaefructus": archaefructus,
                  # Seamless Frontier stage 2 biome flora.
                  "tussock": tussock, "snag": snag, "ephedra": ephedra, "thornbush": thornbush,
                  "frostheath": frostheath, "pityophyllum": pityophyllum, "deadfall": deadfall,
                  "cycadeoidea": cycadeoidea, "sabalites": sabalites,
                  "standbroadleaf": stands.broadleaf, "standconifer": stands.conifer,
                  "standdeadwood": stands.deadwood}
BUILDERS = {template_name(name): builder(module) for name, module in FAMILY_MODULES.items()}
