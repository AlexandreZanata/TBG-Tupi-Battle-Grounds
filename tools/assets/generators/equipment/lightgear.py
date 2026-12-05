"""Build original frontier fire tools from the city's shared artisan surfaces."""

from math import cos, radians, sin, tau

from mathutils import Euler, Vector

import bmesh
import bpy

from generators.explorer_city import surfaces
from generators.explorer_city.joinery import Workshop
from generators.lightgear_spec import FLAME_ANCHORS


def explorer_torch(shop):
    shop.post((0, 0, -0.100), (0.012, 0, 0.300), 0.022, 0.015, "timber",
              sides=8 if shop.close else 6, segments=5 if shop.close else 2,
              crook=0.009, rng=shop.rng)
    shop.turned(0, 0, -0.090, [(0, 0.022), (0.011, 0.025), (0.019, 0.024)], "bronze", 8)
    shop.turned(0, 0, -0.051, [(0, 0.020), (0.009, 0.023), (0.090, 0.023), (0.101, 0.021)],
                "leather", 8)
    shop.turned(0.012, 0, 0.232, [(0, 0.020), (0.017, 0.029), (0.080, 0.042), (0.104, 0.034)],
                "linen", 11, squash=0.90)
    shop.turned(0.012, 0, 0.313, [(0, 0.039), (0.023, 0.033), (0.037, 0.025)], "pitch", 11, squash=0.90)
    shop.turned(0.012, 0, 0.229, [(0, 0.019), (0.009, 0.021), (0.013, 0.025), (0.022, 0.029)],
                "bronze", 10)
    if shop.close:
        shop.rope_wrap((0.012, 0, 0.276), (0, 0, 1), 0.035, 0.024, 3, 0.0039, "madder")
        for tip in ((0.029, 0.011, 0.355), (-0.006, 0.013, 0.350), (0.020, -0.021, 0.349)):
            shop.beam((tip[0] * 0.80, tip[1] * 0.85, 0.320), tip, 0.005, "pitch", 0.003)
    else:
        shop.turned(0.012, 0, 0.264, [(0, 0.035), (0.024, 0.039)], "madder", 7)


def resin_torch(shop):
    shop.post((0, 0, -0.125), (0.017, 0, 0.385), 0.021, 0.017, "planks",
              sides=9 if shop.close else 7, segments=4 if shop.close else 2,
              crook=0.005, rng=shop.rng)
    shop.turned(0, 0, -0.074, [(0, 0.023), (0.015, 0.026), (0.142, 0.025), (0.155, 0.021)],
                "indigo", 10)
    shop.turned(0, 0, -0.125, [(0, 0.017), (0.012, 0.027), (0.029, 0.025)], "bone", 10)
    shop.turned(0.017, 0, 0.322,
                [(0, 0.024), (0.021, 0.029), (0.058, 0.059), (0.073, 0.062), (0.079, 0.053)],
                "patina", 12)
    shop.turned(0.017, 0, 0.385, [(0, 0.052), (0.010, 0.062), (0.022, 0.055)], "bronze", 12)
    shop.turned(0.017, 0, 0.400, [(0, 0.052), (0.019, 0.043), (0.039, 0.025), (0.045, 0.016)],
                "pitch", 11)
    if shop.close:
        for index in range(6):
            a = tau * index / 6
            shop.path([(0.017 + r * cos(a), r * sin(a), z) for r, z in (
                (0.024, 0.339), (0.044, 0.366), (0.055, 0.388), (0.046, 0.411))],
                (0.004, 0.005, 0.006, 0.003), "bronze")


def clay_oil_lamp(shop):
    # The front wick is tucked inside the raised, hand-pinched ceramic spout.
    shop.turned(0, 0, -0.047,
                [(0, 0.048), (0.010, 0.064), (0.040, 0.075), (0.065, 0.071),
                 (0.079, 0.052), (0.079, 0.032), (0.065, 0.027), (0.050, 0.027)],
                "pot", 16, squash=1.03)
    shop.turned(0, 0, -0.040, [(0, 0.056), (0.006, 0.063), (0.011, 0.066)], "bluepot", 16)
    shop.path([(0, -0.055, 0.010), (0, -0.080, 0.017), (0, -0.106, 0.030)],
              (0.032, 0.025, 0.013), "pot")
    shop.beam((0, -0.101, 0.035), (0, -0.097, 0.042), 0.009, "pitch", 0.005)
    shop.path([(0, 0.055, -0.009), (0, 0.092, 0.006), (0, 0.113, 0.038),
               (0, 0.097, 0.061), (0, 0.059, 0.040)],
              (0.015, 0.011, 0.013, 0.012, 0.017), "pot")
    if shop.close:
        for index in range(9):
            a = tau * index / 9 + 0.33
            shop.beam((0.066 * cos(a), 0.068 * sin(a), 0.014),
                      (0.059 * cos(a + 0.16), 0.061 * sin(a + 0.16), 0.024), 0.0028, "bone")
    # Set the attachment origin inside the finger loop so the bowl clears the palm socket.
    bmesh.ops.translate(shop.mesh, verts=list(shop.mesh.verts), vec=Vector((0.0, -0.094, -0.033)))


def frontier_belt_lantern(shop):
    y = -0.055
    shop.path([(0, 0, 0), (0, 0.010, 0.018), (0, -0.018, 0.024),
               (0, -0.048, 0.006), (0, y, -0.052)], 0.010, "leather")
    shop.turned(0, y, -0.061, [(0, 0.049), (0.029, 0.034), (0.045, 0.014), (0.050, 0.011)],
                "patina", 8)
    shop.turned(0, y, -0.176, [(0, 0.035), (0.015, 0.048), (0.026, 0.044)], "bronze", 8)
    shop.turned(0, y, -0.159, [(0, 0.019), (0.022, 0.014), (0.027, 0.009)], "pitch", 8)
    for index in range(4):
        a = tau * (index + 0.5) / 4
        x, dy = cos(a), sin(a)
        shop.path([(0.042 * x, y + 0.042 * dy, -0.155), (0.043 * x, y + 0.043 * dy, -0.105),
                   (0.035 * x, y + 0.035 * dy, -0.057)], 0.006, "bronze")
    # Welded backplate and punched shutters shield the wick beneath the overhanging cap.
    shop.box((0, y + 0.027, -0.111), (0.055, 0.008, 0.087), "iron")
    for z, width in ((-0.140, 0.058), (-0.119, 0.057), (-0.097, 0.053)):
        shop.box((0, y - 0.029, z), (width, 0.007, 0.005), "patina")
    if shop.close:
        for x in (-0.028, 0.028):
            shop.beam((x, y - 0.034, -0.095), (x * 0.82, y - 0.034, -0.139), 0.003, "bronze")


def saddle_lantern(shop):
    y = -0.105
    shop.path([(0, 0.010, 0.004), (0, -0.040, 0.010), (0, -0.090, -0.010),
               (0, y, -0.045)], (0.022, 0.018, 0.014, 0.010), "iron")
    shop.box((0, -0.007, 0), (0.072, 0.040, 0.025), "leather")
    shop.turned(0, y, -0.087, [(0, 0.079), (0.017, 0.077), (0.044, 0.048), (0.052, 0.027)],
                "iron", 10, squash=0.83)
    shop.turned(0, y, -0.205, [(0, 0.043), (0.017, 0.067), (0.035, 0.065)],
                "bronze", 10, squash=0.83)
    shop.turned(0, y, -0.189, [(0, 0.028), (0.017, 0.024), (0.044, 0.011)], "pitch", 8)
    for index in range(5):
        a = tau * index / 5 + tau / 4
        x, dy = cos(a), sin(a)
        shop.path([(0.057 * x, y + 0.047 * dy, -0.176), (0.072 * x, y + 0.060 * dy, -0.116),
                   (0.062 * x, y + 0.051 * dy, -0.075)], 0.008, "bronze")
    shop.box((0, y + 0.038, -0.128), (0.073, 0.013, 0.086), "iron")
    for x in (-0.030, 0.030):
        shop.beam((x, y - 0.044, -0.176), (-x, y - 0.055, -0.083), 0.0045, "patina")
    if shop.close:
        shop.turned(0, y, -0.196, [(0, 0.057), (0.014, 0.068), (0.018, 0.068)],
                    "madder", 10, squash=0.83)
        for x in (-0.020, 0.020):
            shop.turned(x, -0.015, 0.011, [(0, 0.007), (0.005, 0.006)], "bronze", 7)


def portable_campfire(shop):
    count = 9 if shop.close else 7
    for index in range(count):
        a = tau * index / count + shop.rng.uniform(-0.07, 0.07)
        radius = shop.rng.uniform(0.285, 0.312)
        height = shop.rng.uniform(0.083, 0.132)
        color = ("stone", "slate", "stone")[index % 3]
        shop.stone_block((radius * cos(a), radius * sin(a), height * 0.5),
                         (0.178, 0.168, height), shop.rng, color)
    shop.turned(0, 0, 0.005, [(0, 0.278), (0.028, 0.241), (0.038, 0.217)], "pitch", 12)
    for index in range(5 if shop.close else 4):
        angle = 0.22 + 2.39 * index
        rotation = Euler((0, 0, angle))
        x, y = cos(angle), sin(angle)
        height = 0.055 + 0.016 * index
        shop.post((-0.21 * x, -0.21 * y, height), (0.20 * x, 0.20 * y, height + 0.016),
                  0.038, 0.030, "timber", sides=7, segments=3 if shop.close else 1,
                  crook=0.009, rng=shop.rng)
        shop.box((0, 0, height + 0.027), (0.16, 0.045, 0.026), "pitch", rot=rotation)
        if shop.close:
            shop.beam((0.198 * x, 0.198 * y, height + 0.016),
                      (0.205 * x, 0.205 * y, height + 0.016), 0.025, "planks")


MODELS = {
    "equipment_explorer_torch_v1": explorer_torch,
    "equipment_resin_torch_v1": resin_torch,
    "equipment_clay_oil_lamp_v1": clay_oil_lamp,
    "equipment_frontier_belt_lantern_v1": frontier_belt_lantern,
    "equipment_saddle_lantern_v1": saddle_lantern,
    "env_portable_campfire_v1": portable_campfire,
}


def build(recipe, lod=0):
    shop = Workshop(recipe["seed"], lod)
    template = recipe["template"]
    MODELS[template](shop)
    data = shop.finish()
    sharp = [edge for edge in data.edges if edge.is_manifold and edge.calc_face_angle(0.0) > radians(47)]
    bmesh.ops.split_edges(data, edges=sharp)
    mesh = bpy.data.meshes.new(recipe["id"])
    data.to_mesh(mesh)
    data.free()
    for poly in mesh.polygons:
        poly.use_smooth = True
    material = surfaces.material(recipe["sections"]["shape"], (256, 128)[lod])
    # The flame anchor belongs to the game effect. The bare prop never glows by itself.
    tree = material.node_tree
    inputs = tree.nodes["Principled BSDF"].inputs
    tree.links.remove(inputs["Emission Color"].links[0])
    inputs["Emission Strength"].default_value = 0.0
    mesh.materials.append(material)

    root = bpy.data.objects.new("asset_root", None)
    bpy.context.collection.objects.link(root)
    obj = bpy.data.objects.new(recipe["id"], mesh)
    bpy.context.collection.objects.link(obj)
    obj.parent = root
    for name, (x, y, z) in (("attachment_origin", (0, 0, 0)), ("flame_origin", FLAME_ANCHORS[template])):
        marker = bpy.data.objects.new(f"socket_{name}", None)
        bpy.context.collection.objects.link(marker)
        marker.parent = root
        marker.location = (x, -z, y)
