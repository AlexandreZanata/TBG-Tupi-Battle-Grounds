"""Stage one wear LOD in a fresh Blender scene and export it: `asset_root`, the wear rig (`catalog.PARENTS`),
one skinned mesh with one material (OPAQUE or MASK), and the anchors re-read in the exported vertex order.
"""

from math import radians
from pathlib import Path
from tempfile import TemporaryDirectory

import bpy
import numpy as np
from mathutils import Vector
from mathutils.kdtree import KDTree

from exporters.gltf import export_glb
from generators.forest_kit.botanical_atlas import png_rgba_bytes
from generators.sculpt import rigging
from generators.sculpt.bake import png_bytes

from .. import glb_arrays, space
from . import catalog

ALPHA_CUTOFF = 0.5
SHARP_ANGLE = radians(48)
EXPORT = {"export_animations": False, "export_tangents": True}


def _image(name, array, color):
    with TemporaryDirectory() as directory:
        path = Path(directory) / f"{name}.png"
        path.write_bytes(png_rgba_bytes(array) if color else png_bytes(array))
        image = bpy.data.images.load(str(path))
        image.pack()
    image.name = name
    image.colorspace_settings.name = "sRGB" if color else "Non-Color"
    return image


def material(name, maps, alpha, normal=True):
    """Principled material: colour (+ alpha clip), metallic-roughness (R dye, G rough, B metal), normal."""
    mat = bpy.data.materials.new(name)
    mat.use_nodes = True
    mat.use_backface_culling = True
    tree = mat.node_tree
    nodes, links = tree.nodes, tree.links
    shader = nodes["Principled BSDF"]
    colour = nodes.new("ShaderNodeTexImage")
    colour.image = _image(f"{name}_color", maps["color"], True)
    links.new(colour.outputs["Color"], shader.inputs["Base Color"])
    if alpha:
        threshold = nodes.new("ShaderNodeMath")
        threshold.operation = "GREATER_THAN"
        threshold.inputs[1].default_value = ALPHA_CUTOFF
        links.new(colour.outputs["Alpha"], threshold.inputs[0])
        links.new(threshold.outputs[0], shader.inputs["Alpha"])
    mr = nodes.new("ShaderNodeTexImage")
    mr.image = _image(f"{name}_mr", maps["mr"], False)
    split = nodes.new("ShaderNodeSeparateColor")
    links.new(mr.outputs["Color"], split.inputs["Color"])
    links.new(split.outputs["Green"], shader.inputs["Roughness"])
    links.new(split.outputs["Blue"], shader.inputs["Metallic"])
    if normal:
        texture = nodes.new("ShaderNodeTexImage")
        texture.image = _image(f"{name}_normal", maps["normal"], False)
        node = nodes.new("ShaderNodeNormalMap")
        links.new(texture.outputs["Color"], node.inputs["Color"])
        links.new(node.outputs["Normal"], shader.inputs["Normal"])
    return mat


def stage(m, body, weights, uvs, name, maps, alpha, normal):
    """A fresh scene with `asset_root`, the wear rig and the skinned module mesh with its material."""
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.context.scene.render.fps = 30
    root = bpy.data.objects.new("asset_root", None)
    bpy.context.collection.objects.link(root)
    bones = {joint: body.ctx.bones[joint] for joint in catalog.PARENTS}
    armature = rigging.create(root, bones, catalog.PARENTS, "Wear")
    mesh = bpy.data.meshes.new(name)
    points = m.positions() - np.array((0.0, 0.0, body.ground))
    mesh.from_pydata(points.tolist(), [], [list(face) for face in m.faces])
    flat = np.array([c for face in uvs for corner in face for c in corner], dtype=np.float32)
    mesh.uv_layers.new(name="UVMap").data.foreach_set("uv", flat)
    mesh.polygons.foreach_set("use_smooth", np.ones(len(mesh.polygons), dtype=bool))
    mesh.set_sharp_from_angle(angle=SHARP_ANGLE)
    mesh.materials.append(material(name, maps, alpha, normal))
    mesh.update()
    obj = bpy.data.objects.new(name, mesh)
    bpy.context.collection.objects.link(obj)
    rigging.bind(obj, armature, weights, catalog.PARENTS, "Wear")
    return obj


def export(path):
    return export_glb(path, EXPORT)


def exported_order(path, m, ground, values):
    """Re-read an exported LOD and carry per-point `values` (arrays) to the exported vertex order."""
    positions = space.to_reference(glb_arrays.mesh_positions(path), ground)
    tree = KDTree(len(m.points))
    for index, point in enumerate(m.points):
        tree.insert(point, index)
    tree.balance()
    order = np.array([tree.find(Vector(p))[1] for p in positions], dtype=np.int64)
    worst = max((Vector(p) - m.points[i]).length for p, i in zip(positions, order)) if len(order) else 0.0
    if worst > 1e-4:
        raise ValueError(f"{path.name}: an exported vertex is {worst * 1000:.2f} mm from every module point")
    return [np.asarray(value)[order] for value in values]
