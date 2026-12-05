"""Ridden ornithischian mounts: sculpt, bake, rig and animate one Evolution form; export lod0-lod2.

Parasaurolophus and Triceratops share this pipeline, the Prehistoric Wildlife one
(ADR-0042) adapted to mounts:
1. The form's anatomy (`<species>.forms`) on the parametric ADR-0042 skeleton, and its
   masses (`<species>.flesh`, a `flesh.MountBody`), polygonized by OpenVDB
2. Cover weights painted on the sculpt and one procedural hide (`shading.py`)
3. Runtime LOD0 decimated to budget, skinned from mass ownership, region-seamed UVs
4. Cycles bake of 1024 px color/normal and 512 px ORM; LOD1 and LOD2 decimate LOD0,
   keep its UVs, re-skin and carry 512 px and 256 px maps
5. The Game Rig, `socket_saddle`/`socket_rider` on the measured back (`sockets.py`) and
   the mount clip set (`motion.py`) with the species' natural strikes
The origin sits under the saddle, the ground at Z = 0, and the export is at the form's
in-game size (the client renders it at scale 1.0).
"""

import bpy
import numpy as np
from mathutils import Matrix, Vector

from generators import herbivore_mount_family as mount_family
from generators.creature_realism import common
from generators.paleo import _cage, _finish, _material, _points, _seal, _skin, _smaller_maps, _vector, uv
from generators.paleo.body import Skeleton
from generators.sculpt import bake as baking, rigging, surface

from . import motion, shading, sockets

# Triangles per LOD, inside the creature budget (10000, 5000, 2000); horns, crest and frill
# need more silhouette than the ADR-0042 wildlife.
LOD_TRIANGLES = (9200, 4400, 1800)
MAP_SIZES = (1024, 512, 256)
SCULPT_VOXEL = 0.0022  # of the authored snout-to-tail length
RUNTIME_VOXEL = 0.0040


def _sculpt(prims, voxel, matrix, material):
    mesh = surface.field_mesh("Mount sculpt", prims, voxel)
    shading.paint_cover(mesh, prims, voxel * 1.2)
    mesh.transform(matrix)
    sculpt = surface.link("sculpt", mesh)
    for polygon in mesh.polygons:
        polygon.use_smooth = True
    modifier = sculpt.modifiers.new("smooth sculpt", "SUBSURF")
    modifier.levels = modifier.render_levels = 1
    mesh.materials.append(material)
    return sculpt


def _runtime(prims, voxel, matrix, name):
    body = surface.link(name, surface.field_mesh(name, prims, voxel))
    body.data.transform(matrix)
    surface.decimate(body, LOD_TRIANGLES[0])
    _finish(body)
    return body


def _landmarks(prims, body, spec, matrix, scale):
    head = spec["head"]
    eyes, radius = [], head["eye_radius"]
    for prim in prims:
        sign = prim.tags.get("eye")
        if sign:
            center = np.asarray(prim.a)
            outward = center + np.array((sign * radius * 0.9, -radius * 0.25, radius * 0.1))
            eyes.append((tuple(matrix @ _vector(center)), tuple(matrix @ _vector(outward))))
    corner, tip = (matrix @ _vector(point) for point in body.mouth)
    return {
        "eyes": eyes,
        "eye_radius": radius * scale,
        "mouth_z": (tip.z, corner.z),
        "mouth_corner_y": corner.y,
        "snout": tuple(matrix @ _vector(body.sk.snout)),
        "skull_base": tuple(matrix @ _vector(body.sk.skull_base)),
        "head_depth": head["depth"] * scale,
        "length": body.length * scale,
    }


def _station(skeleton, along):
    bones = skeleton.bones()
    hip, chest = bones["spine_01"]
    return np.asarray(hip) + (np.asarray(chest) - np.asarray(hip)) * along


def build(recipe, out_dir, family, forms, body_class, strikes):
    """Build the form the recipe selects from a species' family table, forms, masses and strikes."""
    stage = mount_family.stage(recipe)
    label = f"{family.FAMILY.split('_')[0].title()}{mount_family.STAGES[stage].title()}"
    spec = {**forms[stage], "label": label}
    anatomy, appearance = recipe["sections"]["anatomy"], recipe["sections"]["appearance"]
    skeleton = Skeleton(spec)
    body = body_class(skeleton, spec)
    prims = body.build()
    parents = mount_family.PARENTS
    rest_bones = {name: (np.asarray(head), np.asarray(tail)) for name, (head, tail) in skeleton.bones().items()}

    probe = surface.field_mesh("probe", prims, body.length * RUNTIME_VOXEL * 1.5)
    ground = float(_points(probe)[:, 2].min())
    bpy.data.meshes.remove(probe)
    scale = anatomy["length_m"] / body.length
    seat = _station(skeleton, family.SEAT_ALONG)
    matrix = Matrix.Scale(scale, 4) @ Matrix.Translation((0.0, -float(seat[1]), -ground))
    inverse = matrix.inverted()
    landmarks = _landmarks(prims, body, spec, matrix, scale)

    root = bpy.data.objects.new("asset_root", None)
    bpy.context.collection.objects.link(root)
    sculpt = _sculpt(prims, body.length * SCULPT_VOXEL, matrix,
                     shading.skin_material(appearance, landmarks, spec, recipe["seed"]))
    lod0 = _runtime(prims, body.length * RUNTIME_VOXEL, matrix, f"{label}_LOD0")
    final_bones = {name: (matrix @ _vector(head), matrix @ _vector(tail)) for name, (head, tail) in rest_bones.items()}
    final_bones["root"] = (Vector((0.0, 0.0, 0.0)), Vector((0.0, 0.10, 0.0)))
    depth = spec["head"]["depth"]
    skin0 = _skin(lod0, prims, rest_bones, inverse, body.mouth, depth, body.length)
    uv.unwrap(lod0, skin0, set(), final_bones, spec["plan"])
    _seal(lod0)
    skin0 = _skin(lod0, prims, rest_bones, inverse, body.mouth, depth, body.length)
    size = anatomy["length_m"]
    cage = _cage(lod0, final_bones, size)
    maps = baking.images(shading.COLOR_SIZE)
    lod0.data.materials.clear()
    lod0.data.materials.append(_material(label, 0, maps))
    maps = baking.bake_maps(lod0, [sculpt], cage, maps, ao_distance=0.05 * size, ao_size=512)
    for obj in (sculpt, cage):
        bpy.data.objects.remove(obj)

    lods = [(0, lod0, skin0)]
    for lod in (1, 2):
        copy = bpy.data.objects.new(f"{label}_LOD{lod}", lod0.data.copy())
        bpy.context.collection.objects.link(copy)
        surface.decimate(copy, LOD_TRIANGLES[lod])
        _seal(copy)
        copy.data.materials.clear()
        copy.data.materials.append(_material(label, lod, _smaller_maps(maps, MAP_SIZES[lod], lod)))
        lods.append((lod, copy, _skin(copy, prims, rest_bones, inverse, body.mouth, depth, body.length)))

    armature = rigging.create(root, final_bones, parents, label)
    for _, mesh, weights in lods:
        rigging.bind(mesh, armature, weights, parents, label)
    sockets.place(armature, lod0, final_bones, family.SEAT_ALONG)
    library = motion.MountLibrary(spec, family.LOCOMOTION, family.CONTACT, strikes)
    motion.bake(armature, final_bones, library)
    meshes = [(lod, mesh) for lod, mesh, _ in lods]
    for _, mesh in meshes[1:]:
        mesh.hide_render = False
    return common.export_lod_series(meshes, out_dir)
