"""Render the mount-only attack quick-bar icon, a raptor foot striking with three theropod
talons (256 px, transparent), with Blender.

    blender -b -P tools/ui/claw_icon.py -- OUT_DIR

The same studio as `forge_icons.py`: shapes are modelled from primitives with principled
materials, lit by a warm key and a cool rim, plus a gold-bronze rim that ties the icon to the
frontier HUD. Cycles renders 512 px with the claw framed to fill about 85 % of the picture, and
the result is saved as `dino_claw.png` at 256 px. No outside artwork is involved.
"""

import math
import sys
from pathlib import Path

import bpy
from bpy_extras.object_utils import world_to_camera_view
from mathutils import Vector

OUT = Path(sys.argv[sys.argv.index("--") + 1])
RENDER, SIZE, FILL = 512, 256, 0.85
IVORY, HORN = (0.86, 0.79, 0.62), (0.10, 0.06, 0.03)
HIDE, GROOVE = (0.25, 0.21, 0.10), (0.04, 0.035, 0.02)
PALM = Vector((-0.45, 0.0, 0.35))
LEG = Vector((-0.64, 0.0, 0.77))
# Picture-plane angle (deg), depth, toe length, toe radius, talon length, curl (deg), talon radius.
DIGITS = (
    (16, 0.08, 0.50, 0.095, 0.68, 120, 0.105),
    (-30, -0.10, 0.56, 0.11, 1.20, 150, 0.165),
    (-76, 0.06, 0.44, 0.095, 0.66, 118, 0.105),
)


def reset():
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    scene.render.engine = "CYCLES"
    scene.cycles.samples = 128
    scene.cycles.use_denoising = True
    scene.render.resolution_x = scene.render.resolution_y = RENDER
    scene.render.film_transparent = True
    scene.render.image_settings.color_mode = "RGBA"
    scene.view_settings.view_transform = "Standard"
    world = bpy.data.worlds.new("world")
    world.use_nodes = True
    world.node_tree.nodes["Background"].inputs[0].default_value = (0.32, 0.30, 0.27, 1)
    world.node_tree.nodes["Background"].inputs[1].default_value = 0.2
    scene.world = world
    return scene


def scaled_hide():
    """Voronoi tiles in object space read as reptile scales; their edges darken into grooves."""
    mat = bpy.data.materials.new("hide")
    mat.use_nodes = True
    nodes, links = mat.node_tree.nodes, mat.node_tree.links
    bsdf = nodes["Principled BSDF"]
    bsdf.inputs["Roughness"].default_value = 0.55
    coords = nodes.new("ShaderNodeTexCoord")
    cells = nodes.new("ShaderNodeTexVoronoi")
    cells.feature = "DISTANCE_TO_EDGE"
    cells.inputs["Scale"].default_value = 38.0
    ramp = nodes.new("ShaderNodeValToRGB")
    ramp.color_ramp.elements[0].color = (*GROOVE, 1)
    ramp.color_ramp.elements[1].color = (*HIDE, 1)
    ramp.color_ramp.elements[1].position = 0.14
    relief = nodes.new("ShaderNodeBump")
    relief.inputs["Strength"].default_value = 1.2
    links.new(coords.outputs["Object"], cells.inputs["Vector"])
    links.new(cells.outputs["Distance"], ramp.inputs["Fac"])
    links.new(ramp.outputs["Color"], bsdf.inputs["Base Color"])
    links.new(ramp.outputs["Color"], relief.inputs["Height"])
    links.new(relief.outputs["Normal"], bsdf.inputs["Normal"])
    return mat


def horn():
    """Polished ivory horn that darkens toward the point, driven by the talon's `along` value."""
    mat = bpy.data.materials.new("horn")
    mat.use_nodes = True
    nodes, links = mat.node_tree.nodes, mat.node_tree.links
    bsdf = nodes["Principled BSDF"]
    bsdf.inputs["Roughness"].default_value = 0.3
    bsdf.inputs["Coat Weight"].default_value = 0.35
    along = nodes.new("ShaderNodeAttribute")
    along.attribute_name = "along"
    ramp = nodes.new("ShaderNodeValToRGB")
    stops = ramp.color_ramp.elements
    stops[0].position, stops[0].color = 0.3, (*IVORY, 1)
    stops[1].position, stops[1].color = 0.9, (*HORN, 1)
    mid = stops.new(0.62)
    mid.color = (0.46, 0.33, 0.18, 1)
    grain = nodes.new("ShaderNodeTexNoise")
    grain.inputs["Scale"].default_value = 40.0
    relief = nodes.new("ShaderNodeBump")
    relief.inputs["Strength"].default_value = 0.08
    links.new(along.outputs["Fac"], ramp.inputs["Fac"])
    links.new(ramp.outputs["Color"], bsdf.inputs["Base Color"])
    links.new(grain.outputs["Fac"], relief.inputs["Height"])
    links.new(relief.outputs["Normal"], bsdf.inputs["Normal"])
    return mat


def link(name, verts, faces, mat):
    mesh = bpy.data.meshes.new(name)
    mesh.from_pydata(verts, [], faces)
    mesh.materials.append(mat)
    for poly in mesh.polygons:
        poly.use_smooth = True
    obj = bpy.data.objects.new(name, mesh)
    bpy.context.scene.collection.objects.link(obj)
    return obj


def talon(base, d, n, length, curl, radius, mat, rings=48, sides=24):
    """A laterally flattened horn cone swept along an arc that tightens toward a sharp point;
    `d` is the start direction and `n` the side it hooks toward."""
    side = d.cross(n)
    verts, along, point = [], [], Vector(base)
    for i in range(rings):
        t = i / rings
        a = curl * t ** 1.35
        inner = n * math.cos(a) - d * math.sin(a)
        # Swells just past the toe sheath, then tapers to the point.
        r = radius * (0.8 + 0.2 * math.sin(min(t / 0.15, 1.0) * math.pi / 2)) * (1.0 - t) ** 0.85
        for k in range(sides):
            phi = 2 * math.pi * k / sides
            # The convex back narrows into a keel, as on a real claw.
            width = 0.62 * (1.0 - 0.35 * max(0.0, -math.cos(phi)))
            verts.append(point + inner * (r * math.cos(phi)) + side * (width * r * math.sin(phi)))
            along.append(t)
        point = point + (d * math.cos(a) + n * math.sin(a)) * (length / rings)
    verts.append(point)
    along.append(1.0)
    tip = len(verts) - 1
    ring = lambda i, k: i * sides + k % sides  # noqa: E731
    faces = [list(reversed(range(sides)))]
    faces += [(ring(i, k), ring(i, k + 1), ring(i + 1, k + 1), ring(i + 1, k))
              for i in range(rings - 1) for k in range(sides)]
    faces += [(ring(rings - 1, k), ring(rings - 1, k + 1), tip) for k in range(sides)]
    obj = link("talon", verts, faces, mat)
    obj.data.attributes.new("along", "FLOAT", "POINT").data.foreach_set("value", along)
    return obj


def segment(start, end, radius, mat):
    """A scaly ellipsoid stretched between two points: a toe pad, the palm or the ankle."""
    axis = end - start
    bpy.ops.mesh.primitive_uv_sphere_add(radius=1, segments=32, ring_count=16,
                                         location=(start + end) / 2)
    obj = bpy.context.object
    obj.scale = (axis.length / 2, radius, radius)
    bpy.ops.object.transform_apply(location=False, rotation=False, scale=True)
    obj.rotation_mode = "QUATERNION"
    obj.rotation_quaternion = Vector((1, 0, 0)).rotation_difference(axis)
    obj.data.materials.append(mat)
    for poly in obj.data.polygons:
        poly.use_smooth = True
    return obj


def claw():
    """A scaly foot whose three toes fan out and hook their talons inward; the middle one
    carries the big sickle."""
    hide, ivory = scaled_hide(), horn()
    # A short ankle stub only: the talons, not the leg, must carry the frame at quick-bar size.
    segment(PALM + LEG * 0.3, PALM + Vector((0.05, 0, -0.05)), 0.15, hide)
    segment(PALM + Vector((-0.2, 0, 0.12)), PALM + Vector((0.2, 0, -0.12)), 0.2, hide)
    for angle, depth, toe, toe_r, length, curl, radius in DIGITS:
        a = math.radians(angle)
        d = Vector((math.cos(a), 0, math.sin(a)))
        n = Vector((math.sin(a), 0, -math.cos(a)))  # clockwise in the picture: hooks inward
        root = PALM + Vector((0, depth, 0)) + d * 0.08
        for j in range(3):  # three knuckle pads per toe, like a bird's foot
            segment(root + d * (toe * j / 3 - 0.05), root + d * (toe * (j + 1) / 3 + 0.05),
                    toe_r * (1.0 - 0.05 * j), hide)
        # The talon root sits inside the last pad, so the toe sheathes it.
        talon(root + d * (toe - 0.1), d, n, length, math.radians(curl), radius, ivory)


def fit(scene, cam):
    """Centre the claw and scale the lens so its projected extent fills FILL of the frame."""
    bpy.context.view_layer.update()
    depsgraph = bpy.context.evaluated_depsgraph_get()
    xs, ys = [], []
    for obj in scene.objects:
        if obj.type != "MESH":
            continue
        for v in obj.evaluated_get(depsgraph).data.vertices:
            co = world_to_camera_view(scene, cam, obj.matrix_world @ v.co)
            xs.append(co.x)
            ys.append(co.y)
    k = FILL / max(max(xs) - min(xs), max(ys) - min(ys))
    cam.data.lens *= k
    cam.data.shift_x = ((max(xs) + min(xs)) / 2 - 0.5) * k
    cam.data.shift_y = ((max(ys) + min(ys)) / 2 - 0.5) * k


def stage(scene):
    """A slight three-quarter view under a warm key, a cool rim and a gold-bronze rim."""
    objs = [o for o in scene.objects if o.type == "MESH"]
    points = [o.matrix_world @ Vector(c) for o in objs for c in o.bound_box]
    centre = sum(points, Vector()) / len(points)
    cam_data = bpy.data.cameras.new("cam")
    cam_data.lens = 70
    cam = bpy.data.objects.new("cam", cam_data)
    scene.collection.objects.link(cam)
    cam.location = centre + Vector((0.42, -1.0, 0.3)).normalized() * 9.0
    cam.rotation_euler = (centre - cam.location).to_track_quat("-Z", "Y").to_euler()
    scene.camera = cam
    fit(scene, cam)
    for name, at, energy, color, size in (
        ("key", (-3, -3, 5), 560, (1.0, 0.86, 0.68), 3.0),
        ("rim", (-3, 3, 2), 260, (0.70, 0.82, 1.0), 2.0),
        ("bronze", (3.5, 2.5, 3), 600, (1.0, 0.68, 0.30), 2.0),
        ("fill", (4, -2, 1), 90, (1.0, 0.95, 0.9), 4.0),
    ):
        light = bpy.data.lights.new(name, "AREA")
        light.energy, light.color, light.size = energy, color, size
        obj = bpy.data.objects.new(name, light)
        obj.location = centre + Vector(at)
        obj.rotation_euler = (centre - obj.location).to_track_quat("-Z", "Y").to_euler()
        scene.collection.objects.link(obj)


def main():
    OUT.mkdir(parents=True, exist_ok=True)
    scene = reset()
    claw()
    stage(scene)
    path = OUT / "dino_claw.png"
    scene.render.filepath = str(path)
    bpy.ops.render.render(write_still=True)
    # Supersampled render, stored at the 256 px of the other quick-bar icons.
    image = bpy.data.images.load(str(path))
    image.scale(SIZE, SIZE)
    image.save()


if __name__ == "__main__":
    main()
