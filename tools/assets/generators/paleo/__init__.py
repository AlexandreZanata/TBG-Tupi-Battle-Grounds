"""Prehistoric Wildlife (ADR-0042): sculpt, bake, rig and animate one species; export lod0-lod2.

One pipeline serves the ten species and the Alpha Aucasaurus:
1. Parametric skeleton (`body.py`) from the species spec (`species.py`)
2. Signed-distance masses (`flesh.py`), polygonized by OpenVDB at a sculpt and a runtime voxel
3. Cover weights painted on the sculpt and one procedural hide (`shading.py`)
4. Runtime LOD0 decimated to budget, skinned from mass ownership, region-seamed UVs (`uv.py`)
5. Cycles bake of 1024 px color/normal and 512 px ORM; LOD1 and LOD2 decimate LOD0, keep its
   UVs and weights by re-skinning, and carry 512 px and 256 px downsampled maps
6. Game Rig, the parametric 30 Hz clip library (`motion.py`) and paint-only variants (`variants.py`)
"""

import bmesh
import bpy
import numpy as np
from mathutils import Matrix, Vector

from generators import paleo_family as family
from generators.creature_realism import common
from generators.sculpt import bake as baking, rigging, skinning, surface

from . import motion, shading, uv, variants
from .body import Skeleton
from .flesh import Body
from .species import SPECIES

# Triangles per LOD, inside the creature budget (10000, 5000, 2000).
# The shared skin blends were tuned on ~2 m bodies; larger species blend proportionally wider.
SKIN_REFERENCE_LENGTH = 2.0
LOD_TRIANGLES = (7000, 3000, 1100)
MAP_SIZES = (1024, 512, 256)
SCULPT_VOXEL = 0.0024  # of the authored snout-to-tail length
RUNTIME_VOXEL = 0.0045
SHARD_FACES = 12  # a real shell (an osteoderm, a claw) has hundreds


def _key(template):
    return template[len("paleo_"):-len("_v1")]


def _vector(value):
    return Vector(tuple(float(v) for v in value))


def _points(mesh):
    data = np.empty(len(mesh.vertices) * 3)
    mesh.vertices.foreach_get("co", data)
    return data.reshape(-1, 3)


def _finish(obj):
    data = bmesh.new()
    data.from_mesh(obj.data)
    bmesh.ops.triangulate(data, faces=list(data.faces), quad_method="FIXED", ngon_method="EAR_CLIP")
    bmesh.ops.recalc_face_normals(data, faces=list(data.faces))
    data.to_mesh(obj.data)
    data.free()
    for polygon in obj.data.polygons:
        polygon.use_smooth = True


def _pieces(data):
    """Faces grouped into edge-connected pieces."""
    seen, pieces = set(), []
    for start in data.faces:
        if start in seen:
            continue
        piece, stack = [], [start]
        seen.add(start)
        while stack:
            face = stack.pop()
            piece.append(face)
            for edge in face.edges:
                for other in edge.link_faces:
                    if other not in seen:
                        seen.add(other)
                        stack.append(other)
        pieces.append(piece)
    return pieces


def _seal(obj):
    """Finalize for the factory's closed-shell rule (ART-003-I01).

    Meshing a sole on the ground plane can leave a sub-millimetre shard, and the quadric collapse
    a small hole. Drop pieces of fewer than `SHARD_FACES` faces and lone flaps, fill holes with
    neighbouring UVs and recompute the outward winding. Runs before skinning, so the per-vertex
    weights still match the mesh.
    """
    common.finalize_game_mesh(obj)
    data = bmesh.new()
    data.from_mesh(obj.data)
    shards = [face for piece in _pieces(data) if len(piece) < SHARD_FACES for face in piece]
    flaps = [face for face in data.faces if all(edge.is_boundary for edge in face.edges)]
    bmesh.ops.delete(data, geom=list(set(shards + flaps)), context="FACES")
    bmesh.ops.delete(data, geom=[vert for vert in data.verts if not vert.link_faces], context="VERTS")
    boundary = [edge for edge in data.edges if edge.is_boundary]
    if boundary:
        made = bmesh.ops.holes_fill(data, edges=boundary, sides=0)["faces"]
        made = bmesh.ops.triangulate(data, faces=made, quad_method="FIXED", ngon_method="EAR_CLIP")["faces"]
        layer = data.loops.layers.uv.active
        new = set(made)
        for face in made:
            for loop in face.loops:
                other = next((l for l in loop.vert.link_loops if l.face not in new), None)
                if layer is not None and other is not None:
                    loop[layer].uv = other[layer].uv
    bmesh.ops.recalc_face_normals(data, faces=list(data.faces))
    data.to_mesh(obj.data)
    data.free()
    for polygon in obj.data.polygons:
        polygon.use_smooth = True


def _sculpt(prims, voxel, matrix, material):
    mesh = surface.field_mesh("Paleo sculpt", prims, voxel)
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


def _skin(obj, prims, rest_bones, inverse, mouth, depth, length):
    corner, tip = mouth
    reference = np.array([tuple(inverse @ vertex.co) for vertex in obj.data.vertices])

    def split(points, totals):
        skinning.mouth_split(points, totals, corner, tip, depth * 0.06, depth * 0.35)

    return skinning.skin(reference, prims, rest_bones, split, max(1.0, length / SKIN_REFERENCE_LENGTH))


def _cage(body, final_bones, size):
    segments = [(head, tail) for name, (head, tail) in final_bones.items() if name != "root"]
    heads = np.array([tuple(head) for head, _ in segments])
    tails = np.array([tuple(tail) for _, tail in segments])
    axis = tails - heads
    lengths = np.maximum((axis ** 2).sum(axis=1), 1e-12)

    def extrude(_, point):
        offset = np.array(tuple(point)) - heads
        t = np.clip((offset * axis).sum(axis=1) / lengths, 0.0, 1.0)
        nearest = np.linalg.norm(offset - t[:, None] * axis, axis=1).min()
        return float(np.clip(0.5 * nearest, 0.004 * size, 0.024 * size))

    return baking.uniform_cage(body, extrude)


def _landmarks(skeleton, body, spec, matrix, scale):
    head = spec["head"]
    radius = head["eye_radius"]
    eyes = []
    for sign in (1.0, -1.0):
        center = skeleton.eye + np.array((sign * head["width"] * 0.42, 0.0, 0.0))
        outward = center + np.array((sign * radius * 0.9, -radius * 0.25, radius * 0.1))
        eyes.append((tuple(matrix @ _vector(center)), tuple(matrix @ _vector(outward))))
    corner, tip = (matrix @ _vector(point) for point in body.mouth)
    return {
        "eyes": eyes,
        "eye_radius": radius * scale,
        "mouth_z": (tip.z, corner.z),
        "mouth_corner_y": corner.y,
        "snout": tuple(matrix @ _vector(skeleton.snout)),
        "skull_base": tuple(matrix @ _vector(skeleton.skull_base)),
        "head_depth": head["depth"] * scale,
        "length": body.length * scale,
    }


def _material(label, lod, images):
    material = baking.runtime_material(images)
    material.name = f"{label}_LOD_{lod} hide"
    return material


def _smaller_maps(maps, size, lod):
    images = {}
    for name, image in maps.items():
        target = size if name != "orm" else size // 2
        array = baking.pixels(image)
        made = baking.new_image(f"{name}_lod{lod}", target, image.colorspace_settings.name)
        baking.store(made, baking.downsample(array, target))
        images[name] = made
    return baking.pack(images)


def build(recipe, out_dir=None):
    key = _key(recipe["template"])
    spec = {**SPECIES[key], "label": key.replace("_", " ").title().replace(" ", "")}
    family_spec = family.SPECIES[key]
    parents = family.parents(spec["plan"], family_spec["tail"])
    anatomy, appearance = recipe["sections"]["anatomy"], recipe["sections"]["appearance"]
    skeleton = Skeleton(spec)
    body = Body(skeleton, spec)
    prims = body.build()
    rest_bones = {name: (np.asarray(head), np.asarray(tail)) for name, (head, tail) in skeleton.bones().items()}

    probe = surface.field_mesh("probe", prims, body.length * RUNTIME_VOXEL * 1.5)
    ground = float(_points(probe)[:, 2].min())
    bpy.data.meshes.remove(probe)
    scale = anatomy["length_m"] / body.length
    matrix = Matrix.Scale(scale, 4) @ Matrix.Translation((0.0, 0.0, -ground))
    inverse = matrix.inverted()
    landmarks = _landmarks(skeleton, body, spec, matrix, scale)
    spec["scars"] = "scars" in spec["features"]

    root = bpy.data.objects.new("asset_root", None)
    bpy.context.collection.objects.link(root)
    sculpt = _sculpt(prims, body.length * SCULPT_VOXEL, matrix,
                     shading.skin_material(appearance, landmarks, spec, recipe["seed"]))
    lod0 = _runtime(prims, body.length * RUNTIME_VOXEL, matrix, f"{spec['label']}_LOD0")
    final_bones = {name: (matrix @ _vector(head), matrix @ _vector(tail)) for name, (head, tail) in rest_bones.items()}
    final_bones["root"] = (Vector((0.0, 0.0, 0.0)), Vector((0.0, 0.10, 0.0)))
    depth = spec["head"]["depth"]
    skin0 = _skin(lod0, prims, rest_bones, inverse, body.mouth, depth, body.length)
    sail_landmarks = landmarks if "sail_crest" in spec["features"] else None
    uv.unwrap(lod0, skin0, set(), final_bones, spec["plan"], sail_landmarks)
    _seal(lod0)
    skin0 = _skin(lod0, prims, rest_bones, inverse, body.mouth, depth, body.length)
    size = anatomy["length_m"]
    cage = _cage(lod0, final_bones, size)
    maps = baking.images(shading.COLOR_SIZE)
    lod0.data.materials.clear()
    lod0.data.materials.append(_material(spec["label"], 0, maps))
    maps = baking.bake_maps(lod0, [sculpt], cage, maps, ao_distance=0.05 * size, ao_size=512)
    for obj in (sculpt, cage):
        bpy.data.objects.remove(obj)

    lods = [(0, lod0, skin0)]
    targets = (LOD_TRIANGLES[0], LOD_TRIANGLES[1], spec.get("lod2_triangles", LOD_TRIANGLES[2]))
    for lod in (1, 2):
        copy = bpy.data.objects.new(f"{spec['label']}_LOD{lod}", lod0.data.copy())
        bpy.context.collection.objects.link(copy)
        surface.decimate(copy, targets[lod])
        _seal(copy)
        copy.data.materials.clear()
        copy.data.materials.append(_material(spec["label"], lod, _smaller_maps(maps, MAP_SIZES[lod], lod)))
        lods.append((lod, copy, _skin(copy, prims, rest_bones, inverse, body.mouth, depth, body.length)))

    armature = rigging.create(root, final_bones, parents, spec["label"])
    for _, mesh, weights in lods:
        rigging.bind(mesh, armature, weights, parents, spec["label"])
    library = motion.Library(key, spec, family_spec, family.clips(key).values(), family_spec["tail"])
    motion.bake(armature, final_bones, library)
    meshes = [(lod, mesh) for lod, mesh, _ in lods]
    for _, mesh in meshes[1:]:
        mesh.hide_render = False
    variants.export(recipe["id"], meshes, out_dir)
    return common.export_lod_series(meshes, out_dir)


BUILDERS = {family.template_name(key): build for key in family.SPECIES}
