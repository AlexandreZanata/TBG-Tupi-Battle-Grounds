"""One connected theropod body with a by-recipe offline color bake."""

from math import pi

import bmesh
import bpy

from . import animation, rig
from .anatomy import ARM, LEG, limb_stations, spine_stations
from .loft import bridge, cap, ring, branch_border
from .paint import atlas, color_sampler, material

BODY_SIDES = 16
LIMB_SIDES = 8
# Root windows are anchored to the three collar or hip rings. A side limb
# grows out of the hole's existing edges, with no overlap or boolean join.
WINDOWS = ((8, ARM), (12, LEG))
LIMB_PHASE = pi * 1.25


def _side_region(side, left, right):
    return left if side == 1 else right


def _tag(regions, vertices, value):
    if regions is not None:
        for vertex in vertices:
            vertex[regions] = value


def _body(mesh, anatomy, regions):
    stations = list(spine_stations(anatomy))
    rings = [ring(mesh, center, width, depth, BODY_SIDES, (0, 2))
             for _, center, width, depth in stations]
    for index in range(len(rings) - 1):
        has_window = any(start <= index < start + 2 for start, _ in WINDOWS)
        bridge(mesh, rings[index], rings[index + 1],
               omit={BODY_SIDES - 2, BODY_SIDES - 1, 8, 9} if has_window else ())
    cap(mesh, rings[0])
    cap(mesh, rings[-1])

    for start, chain in WINDOWS:
        for side, sector in ((1, BODY_SIDES - 2), (-1, 10)):
            region = (_side_region(side, rig.LEFT_LEG, rig.RIGHT_LEG) if chain is LEG
                      else _side_region(side, rig.LEFT_ARM, rig.RIGHT_ARM))
            previous = branch_border(rings, start, sector, side)
            limb = list(limb_stations(chain, anatomy, side))
            for _, center, across, depth in limb:
                current = ring(mesh, center, across, depth, LIMB_SIDES, (0, 1),
                               phase=LIMB_PHASE, side=side)
                _tag(regions, current, region)
                bridge(mesh, previous, current)
                previous = current
            _tag(regions, (cap(mesh, previous),), region)
    return dict((name, (center, across, depth)) for name, center, across, depth in stations)


def _detail(mesh, sections, axes, color, regions, region):
    """Add a small closed rigid shell to the same material and mesh primitive."""
    rings = [ring(mesh, center, across, depth, 8, axes) for center, across, depth in sections]
    before = set(mesh.faces)
    for left, right in zip(rings, rings[1:]):
        bridge(mesh, left, right)
    centers = (cap(mesh, rings[0]), cap(mesh, rings[-1]))
    for section in (*rings, centers):
        _tag(regions, section, region)
    for face in mesh.faces:
        if face not in before:
            face.material_index = color


def _face(mesh, stations, side, regions):
    (cx, cy, cz), across, depth = stations["jaw_hinge"]
    eye = side * across * .94
    _detail(mesh, [((eye * .91, cy - .016, cz + depth * .52), .028, .019),
                   ((eye * 1.04, cy - .016, cz + depth * .52), .037, .025),
                   ((eye * 1.13, cy - .016, cz + depth * .52), .017, .013)], (1, 2), 1, regions, rig.EYE)
    _detail(mesh, [((eye * 1.12, cy - .025, cz + depth * .55), .015, .012),
                   ((eye * 1.16, cy - .025, cz + depth * .55), .013, .010)], (1, 2), 2, regions, rig.EYE)
    for name in ("jaw_front", "snout"):
        (_, y, z), width, height = stations[name]
        _detail(mesh, [((side * width * .79, y, z - height * .64), .013, .014),
                       ((side * width * .70, y + .008, z - height * 1.07), .005, .006)], (0, 1), 3, regions, rig.TOOTH)


def _claws(mesh, anatomy, chain, side, regions):
    _, (x, y, z), across, depth = list(limb_stations(chain, anatomy, side))[-1]
    size = 1.0 if chain is LEG else .45
    region = (_side_region(side, rig.LEFT_TALON, rig.RIGHT_TALON) if chain is LEG
              else _side_region(side, rig.LEFT_CLAW, rig.RIGHT_CLAW))
    for toe, spread in enumerate((-.65, 0, .65)):
        toe_x = x + side * spread * across
        tip = depth + size * (.096 if toe == 1 else .057)
        _detail(mesh, [((toe_x, y - depth * .63, z + .013 * size), .025 * size, .032 * size),
                       ((toe_x, y - depth - .016 * size, z + .016 * size), .019 * size, .024 * size),
                       ((toe_x, y - tip, z - .012 * size), .004 * size, .005 * size)], (0, 2), 3, regions, region)


def _normalize(mesh, height):
    low = min(vertex.co.z for vertex in mesh.verts)
    high = max(vertex.co.z for vertex in mesh.verts)
    size = height / (high - low)
    for vertex in mesh.verts:
        vertex.co *= size
        vertex.co.z -= low * size
    return size, low


def build(recipe, *, animated=False):
    anatomy = recipe["sections"]["anatomy"]
    height = anatomy["height_m"]
    mesh = bmesh.new()
    regions = mesh.verts.layers.int.new(rig.REGION_LAYER) if animated else None
    stations = _body(mesh, anatomy, regions)
    for side in (-1, 1):
        _face(mesh, stations, side, regions)
        _claws(mesh, anatomy, LEG, side, regions)
        _claws(mesh, anatomy, ARM, side, regions)
    # The centers of open branch windows are unused; omit those vertices.
    bmesh.ops.delete(mesh, geom=[vertex for vertex in mesh.verts if not vertex.link_edges], context="VERTS")
    scale, ground = _normalize(mesh, height)
    bmesh.ops.recalc_face_normals(mesh, faces=list(mesh.faces))
    if any(not edge.is_manifold for edge in mesh.edges):
        raise ValueError("the theropod loft has an open or non-manifold edge")
    image = atlas(mesh, color_sampler(recipe["sections"]["appearance"], height, recipe["seed"]))
    for face in mesh.faces:
        face.smooth = not face.material_index
        face.material_index = 0
    bmesh.ops.triangulate(mesh, faces=list(mesh.faces), quad_method="FIXED", ngon_method="EAR_CLIP")
    data = bpy.data.meshes.new("Theropod unified loft")
    mesh.to_mesh(data)
    mesh.free()

    root = bpy.data.objects.new("asset_root", None)
    body = bpy.data.objects.new("theropod_body", data)
    body.parent = root
    body.data.materials.append(material(image))
    bpy.context.collection.objects.link(root)
    bpy.context.collection.objects.link(body)
    if animated:
        armature, points = rig.attach(root, body, anatomy, scale, ground)
        animation.bake(armature, points)


def build_pilot(recipe):
    """Add the canonical Game Rig and clips to the existing loft."""
    build(recipe, animated=True)
