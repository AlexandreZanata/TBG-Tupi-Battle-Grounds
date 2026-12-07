"""Regional ancestral gateways: one declarative builder per biome, all on the original gateway's anchors.

Each template is generated at build time from its recipe seed: the biome atlas is
baked, the closed shells are assembled for the requested LOD, joined into one
primitive and parented with the four fixed sockets under `asset_root`.
"""

import shutil

import bmesh
import bpy

from generators.sculpt.bake import runtime_material

from . import atlas, basin, forest, highlands
from .kit import SOCKETS, GatewayModel

BIOMES = {
    "env_gateway_forest_roots_v1": ("forest", forest),
    "env_gateway_basin_basalt_v1": ("basin", basin),
    "env_gateway_highlands_monolith_v1": ("highlands", highlands),
}
TEMPLATES = tuple(BIOMES)
LODS = (0, 1, 2, 3)


def material(biome, seed, lod):
    paths = atlas.write(biome, seed, lod)
    images = {}
    for key, role, space in (("color", "basecolor", "sRGB"), ("normal", "normal", "Non-Color"),
                             ("orm", "orm", "Non-Color")):
        image = bpy.data.images.load(str(paths[role]))
        image.colorspace_settings.name = space
        image.pack()
        images[key] = image
    shutil.rmtree(paths["basecolor"].parent, ignore_errors=True)
    mat = runtime_material(images)
    mat.name = f"Ancestral gateway | {biome} stone, growth and bronze"
    for node in mat.node_tree.nodes:
        if node.type == "NORMAL_MAP":
            node.inputs["Strength"].default_value = 0.85
    return mat


def build(recipe, lod=0):
    biome, module = BIOMES[recipe["template"]]
    m = GatewayModel(material(biome, recipe["seed"], lod), recipe["seed"], lod, module.GRAIN)
    module.assemble(m)
    bpy.ops.object.select_all(action="DESELECT")
    for ob in m.objects:
        ob.select_set(True)
    bpy.context.view_layer.objects.active = m.objects[0]
    bpy.ops.object.join()
    mesh = bpy.context.object
    mesh.name = recipe["id"] + "_architecture"
    mesh.data.name = mesh.name
    # Triangulated caps let the exporter write MikkTSpace tangents for the baked normal map.
    data = bmesh.new()
    data.from_mesh(mesh.data)
    bmesh.ops.triangulate(data, faces=data.faces[:], quad_method="BEAUTY", ngon_method="BEAUTY")
    data.to_mesh(mesh.data)
    data.free()
    root = bpy.data.objects.new("asset_root", None)
    bpy.context.collection.objects.link(root)
    mesh.parent = root
    for label, pos in SOCKETS.items():
        ob = bpy.data.objects.new(label, None)
        bpy.context.collection.objects.link(ob)
        ob.location = pos
        ob.empty_display_size = 0.10
        ob.parent = root
    return m
