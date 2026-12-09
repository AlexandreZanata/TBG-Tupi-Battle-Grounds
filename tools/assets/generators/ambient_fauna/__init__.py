"""ENV11-ENV12 ambient birds and small fauna and the Seamless Frontier far-biome animals: Blender
builders that export their own LOD chains.

Each builder is called as `build(recipe, out_dir=Path)`, writes `lod0.glb` (and further
levels) into `out_dir` and returns the export settings it applied.
"""

from . import birds, dragonfly, tetrapods

BUILDERS = {
    "fauna_confuciusornis_v1": birds.build_confuciusornis,
    "fauna_ichthyornis_v1": birds.build_ichthyornis,
    "fauna_eoenantiornis_v1": birds.build_eoenantiornis,
    "fauna_eomaia_v1": tetrapods.build_eomaia,
    "fauna_yabeinosaurus_v1": tetrapods.build_yabeinosaurus,
    "fauna_callobatrachus_v1": tetrapods.build_callobatrachus,
    "fauna_sinaeschnidia_v1": dragonfly.build_sinaeschnidia,
    "fauna_gobekko_v1": tetrapods.build_gobekko,
    "fauna_dicrostonyx_v1": tetrapods.build_dicrostonyx,
    "fauna_argentavis_v1": birds.build_argentavis,
}
