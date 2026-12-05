"""Field-kit icons of the wearables (ART-017): 256 x 256 RGBA studio portraits in the `render_icons.py` style,
rendered from each published wear module's LOD 0, and modelled rings for the items without a module.

Paired pieces (gloves, bracers, armbands, pauldrons, gauntlets) show their left piece only; every piece is
framed from the side that reads best for its slot.

blender --background --factory-startup --python render_wear_icons.py -- [<item id> ...]
"""

import math
import sys
from pathlib import Path

import bmesh
import bpy
from mathutils import Vector

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
sys.path.insert(0, str(Path(__file__).resolve().parent))
from generators.identity.wear import catalog  # noqa: E402
from render_icons import ASSETS, _render_one, _setup_studio  # noqa: E402

OUT = ASSETS / "ui" / "field-kit" / "wear"
SIZE = 256
# Camera direction (Blender space, -Y is the wearer's front), zoom and height bias per slot.
VIEWS = {
    "chest": ((0.55, -1.0, 0.22), 1.95, 0.0), "legs": ((0.5, -1.0, 0.18), 1.95, 0.0),
    "feet": ((0.85, -1.0, 0.30), 1.90, 0.0), "hands": ((0.9, -0.7, 0.35), 1.90, 0.0),
    "head": ((0.75, -1.0, 0.25), 1.90, 0.0), "shoulders": ((0.9, -0.8, 0.45), 1.90, 0.0),
    "arms": ((0.9, -0.6, 0.30), 1.90, 0.0), "waist": ((0.45, -1.0, 0.45), 1.95, 0.0),
    "utility": ((0.9, -0.9, 0.25), 1.90, 0.0), "back": ((-0.55, 1.0, 0.25), 1.95, 0.0),
    "backpack": ((-0.6, 1.0, 0.30), 1.95, 0.0), "amulet": ((0.35, -1.0, 0.15), 1.90, 0.0),
    "ring": ((0.6, -1.0, 0.55), 1.45, 0.0),
}
PAIRED = ("hands", "arms", "shoulders")
# Utility pieces hang from a hip strap; the icon shows the piece and the strap's nearest stretch.
CROP_UTILITY_M = 0.20


def _trim(item):
    """A `keep` hook: drop the importer's bone shape, and the right piece of a pair or a hanger's far side."""
    slot = item["wear"]["slot"]

    def keep(added):
        for obj in list(added):
            if obj.type == "MESH" and obj.name.startswith("Icosphere"):
                bpy.data.objects.remove(obj, do_unlink=True)
                added.remove(obj)
        mesh = next(obj for obj in added if obj.type == "MESH")
        if slot in PAIRED:
            _drop(mesh, lambda co: co.x < 0.0)
        elif slot == "utility":
            centre = _heaviest_side(mesh)
            _drop(mesh, lambda co: (co - centre).length > CROP_UTILITY_M)
    return keep


def _drop(obj, test):
    data = bmesh.new()
    data.from_mesh(obj.data)
    gone = [vertex for vertex in data.verts if test(vertex.co)]
    bmesh.ops.delete(data, geom=gone, context="VERTS")
    data.to_mesh(obj.data)
    data.free()
    obj.data.update()


def _heaviest_side(obj):
    """The centre of the vertices furthest from the hip ring's axis (the hanging piece)."""
    points = [vertex.co for vertex in obj.data.vertices]
    reach = sorted(points, key=lambda co: -(co.x ** 2 + co.y ** 2))[:max(len(points) // 6, 1)]
    return sum(reach, Vector()) / len(reach)


def _material(name, colour, rough=0.6, metal=0.0):
    material = bpy.data.materials.new(name)
    material.use_nodes = True
    shader = material.node_tree.nodes["Principled BSDF"]
    shader.inputs["Base Color"].default_value = (*colour, 1.0)
    shader.inputs["Roughness"].default_value = rough
    shader.inputs["Metallic"].default_value = metal
    return material


def _curve(name, points, radius, material, cyclic=True):
    data = bpy.data.curves.new(name, "CURVE")
    data.dimensions = "3D"
    data.bevel_depth = radius
    data.bevel_resolution = 3
    spline = data.splines.new("POLY")
    spline.points.add(len(points) - 1)
    for point, co in zip(spline.points, points):
        point.co = (*co, 1.0)
    spline.use_cyclic_u = cyclic
    obj = bpy.data.objects.new(name, data)
    obj.data.materials.append(material)
    bpy.context.scene.collection.objects.link(obj)
    return obj


def _fiber_ring():
    """Three plant-fibre strands braided around a 22 mm ring, bound with a knot."""
    fibre = [_material(f"fibre_{k}", colour, 0.85) for k, colour in
             enumerate(((0.34, 0.25, 0.12), (0.26, 0.18, 0.09), (0.42, 0.33, 0.18)))]
    objects = []
    for k in range(3):
        points = []
        for step in range(240):
            t = 2 * math.pi * step / 240
            phase = 9 * t + 2 * math.pi * k / 3
            radius = 0.011 + 0.0016 * math.cos(phase)
            points.append((radius * math.cos(t), radius * math.sin(t), 0.0016 * math.sin(phase)))
        objects.append(_curve(f"strand_{k}", points, 0.0011, fibre[k]))
    knot = [(0.0125 + 0.002 * math.cos(a), 0.0025 * math.sin(a), 0.002 * math.sin(2 * a)) for a in
            [2 * math.pi * s / 40 for s in range(40)]]
    objects.append(_curve("knot", knot, 0.0012, fibre[1]))
    return objects


def _tooth_ring():
    """A dark cord band holding a predator tooth, bound by a wrap of sinew."""
    cord = _material("cord", (0.07, 0.045, 0.028), 0.8)
    ivory = _material("tooth", (0.72, 0.64, 0.46), 0.35)
    sinew = _material("sinew", (0.36, 0.27, 0.15), 0.75)
    band = [(0.0105 * math.cos(t), 0.0105 * math.sin(t), 0.0) for t in [2 * math.pi * s / 64 for s in range(64)]]
    objects = [_curve("band", band, 0.0018, cord)]
    tooth = []
    for step in range(24):
        s = step / 23
        bend = 0.006 * s * s
        tooth.append((0.012 + 0.022 * s, -bend, 0.0))
    data = bpy.data.curves.new("tooth", "CURVE")
    data.dimensions = "3D"
    data.bevel_depth = 0.0042
    data.bevel_resolution = 4
    spline = data.splines.new("POLY")
    spline.points.add(len(tooth) - 1)
    for k, (point, co) in enumerate(zip(spline.points, tooth)):
        point.co = (*co, 1.0)
        point.radius = max(1.0 - k / 23, 0.05)
    obj = bpy.data.objects.new("tooth", data)
    obj.data.materials.append(ivory)
    bpy.context.scene.collection.objects.link(obj)
    objects.append(obj)
    wrap = [(0.0125 + 0.0008 * s, 0.0048 * math.cos(9 * t), 0.0048 * math.sin(9 * t)) for s, t in
            [(k / 60, 2 * math.pi * k / 60) for k in range(60)]]
    objects.append(_curve("wrap", wrap, 0.0007, sinew, cyclic=False))
    return objects


RINGS = {"fiber_ring": _fiber_ring, "tooth_ring": _tooth_ring}


def _render_ring(scene, cam, item_id):
    objects = RINGS[item_id]()
    bpy.context.view_layer.update()
    direction, zoom, _ = VIEWS["ring"]
    corners = [obj.matrix_world @ Vector(corner) for obj in objects for corner in obj.bound_box]
    centre = sum(corners, Vector()) / len(corners)
    view = Vector(direction).normalized()
    quat = (-view).to_track_quat("-Z", "Y")
    right, up = quat @ Vector((1, 0, 0)), quat @ Vector((0, 1, 0))
    extent = max(max(abs((p - centre).dot(right)) for p in corners), max(abs((p - centre).dot(up)) for p in corners)) * 2
    cam.data.ortho_scale = extent * (zoom / 1.80)
    cam.location = centre + view * 1.0
    cam.rotation_euler = quat.to_euler()
    cam.data.clip_start = 0.01
    scene.render.filepath = str(OUT / f"{item_id}.png")
    bpy.ops.render.render(write_still=True)
    for obj in objects:
        bpy.data.objects.remove(obj, do_unlink=True)


def main():
    wanted = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
    items = [item for item in catalog.wearables().values() if not wanted or item["id"] in wanted]
    OUT.mkdir(parents=True, exist_ok=True)
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    cam = _setup_studio(scene, False, SIZE)
    done = []
    for item in items:
        if item["id"] in RINGS:
            _render_ring(scene, cam, item["id"])
            done.append(item["id"])
            continue
        relative = f"equipment/{catalog.asset_id(item['id'])}/lod0.glb"
        if not (ASSETS / relative).is_file():
            continue
        direction, zoom, bias = VIEWS[item["wear"]["slot"]]
        _render_one(scene, cam, item["id"], relative, direction, zoom, bias, OUT, _trim(item))
        done.append(item["id"])
    print(f"WEAR_ICONS {len(done)} {' '.join(done)}")


if __name__ == "__main__":
    main()
