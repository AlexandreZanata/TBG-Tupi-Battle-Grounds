"""Seamless Frontier biome rocks: sculpted landforms baked to PBR maps with a full LOD chain.

Each template builds its landform's distance field (`forms`), polygonises a high-resolution
sculpt and a runtime surface, decimates the runtime surface to the LOD0 budget, unwraps
it, bakes the procedural stone (`stones`) through a cage, then exports every level: the
same surface collapsed further, with the baked maps box-filtered to the level's size.
Every level is a closed, outward-wound two-manifold (ART-003-I01).
"""

from math import radians
from pathlib import Path

import bmesh
import bpy

from exporters.gltf import export_glb
from generators.frontier_geology_family import FORMS as SPECS, template_name
from generators.sculpt import bake, surface

from . import field, forms, stones

EXPORT = {"export_tangents": True, "export_extras": True}
RETRY = (1.0, 0.96, 1.04, 0.92, 1.08, 0.88, 1.12)


def _triangulate(obj):
    """Triangulate and drop the back-to-back face pairs a collapse can leave behind.

    Such a pair shares one vertex triple; it passes an edge count but `Mesh.validate` (run
    by the glTF exporter) deletes it, which would open the exported shell.
    """
    data = bmesh.new()
    data.from_mesh(obj.data)
    bmesh.ops.triangulate(data, faces=list(data.faces), quad_method="FIXED", ngon_method="EAR_CLIP")
    groups = {}
    for face in data.faces:
        groups.setdefault(frozenset(v.index for v in face.verts), []).append(face)
    twins = [face for faces in groups.values() if len(faces) > 1 for face in faces]
    if twins:
        bmesh.ops.delete(data, geom=twins, context="FACES_ONLY")
        loose = [edge for edge in data.edges if not edge.link_faces]
        bmesh.ops.delete(data, geom=loose, context="EDGES")
        bmesh.ops.delete(data, geom=[v for v in data.verts if not v.link_faces], context="VERTS")
    bmesh.ops.recalc_face_normals(data, faces=list(data.faces))
    data.to_mesh(obj.data)
    data.free()
    obj.data.validate()
    for polygon in obj.data.polygons:
        polygon.use_smooth = True


def _open_edges(obj):
    """Edges that break the validator's shell rule once positions are welded at 1e-5 m (ART-003-I01)."""
    ids, weld = [], {}
    for vertex in obj.data.vertices:
        ids.append(weld.setdefault(tuple(round(c, 5) for c in vertex.co), len(weld)))
    edges = {}
    for polygon in obj.data.polygons:
        corners = [ids[i] for i in polygon.vertices]
        if len(set(corners)) < len(corners):
            return 1
        for start, end in zip(corners, corners[1:] + corners[:1]):
            edges[(start, end)] = edges.get((start, end), 0) + 1
    return sum(1 for (start, end), count in edges.items() if count != 1 or edges.get((end, start)) != 1)


def _decimate(obj, triangles):
    """Collapse toward a triangle target; repeat while a pass stops well short of it."""
    for _ in range(3):
        current = surface.triangle_count(obj)
        if current <= triangles * 1.02:
            return
        modifier = obj.modifiers.new("lod", "DECIMATE")
        modifier.decimate_type = "COLLAPSE"
        modifier.ratio = triangles / current
        modifier.use_collapse_triangulate = True
        surface.apply_modifiers(obj)
        _triangulate(obj)


def _unwrap(obj):
    bpy.ops.object.select_all(action="DESELECT")
    obj.select_set(True)
    bpy.context.view_layer.objects.active = obj
    bpy.ops.object.mode_set(mode="EDIT")
    bpy.ops.mesh.select_all(action="SELECT")
    bpy.ops.uv.smart_project(angle_limit=radians(55), island_margin=0.004, area_weight=0.0, correct_aspect=True,
                             scale_to_bounds=False)
    bpy.ops.uv.pack_islands(margin=0.006, rotate=True, shape_method="CONCAVE", scale=True)
    bpy.ops.object.mode_set(mode="OBJECT")


def _level_images(images, size, prefix):
    """Box-filtered copies of the baked maps for a far level (ORM stays at half size)."""
    out = {}
    for key, image in images.items():
        target = size if key != "orm" else max(size // 2, 32)
        pixels = bake.pixels(image)
        if pixels.shape[0] != target:
            pixels = bake.downsample(pixels, target)
        copy = bake.new_image(f"{prefix}_{key}", target, image.colorspace_settings.name)
        bake.store(copy, pixels)
        out[key] = copy
    return bake.pack(out)


def _collapse(name, base, target, parent, label):
    """A decimated copy of the LOD0 surface; nudge the target until the shell stays closed."""
    for scale in RETRY:
        body = surface.link(name, base.copy(), parent)
        _decimate(body, int(target * scale))
        _triangulate(body)
        if not _open_edges(body):
            return body
        bpy.data.objects.remove(body)
    raise ValueError(f"{label} does not stay closed near {target} triangles")


def build(recipe, out_dir=None):
    out_dir = Path(out_dir)
    name = recipe["template"]
    spec = SPECS[name]
    params = recipe["sections"]["shape"]
    items, erosion, landmarks = forms.FORMS[spec["form"]](params, int(recipe["seed"]))
    size = params["size_m"]
    root = bpy.data.objects.new("asset_root", None)
    bpy.context.collection.objects.link(root)
    voxel = size * spec["voxel"]
    sculpt = surface.link("sculpt", field.field_mesh(f"{name} sculpt", items, voxel, erosion))
    for polygon in sculpt.data.polygons:
        polygon.use_smooth = True
    sculpt.data.materials.append(stones.MATERIALS[spec["form"]](params, landmarks))
    body = surface.link(recipe["id"], field.field_mesh(f"{name} runtime", items, voxel * 1.3, erosion, smooth=4))
    triangles = spec["triangles"]
    _decimate(body, triangles[0])
    _triangulate(body)
    if _open_edges(body):
        raise ValueError(f"{recipe['id']} LOD0 is not closed")
    _unwrap(body)
    cage = bake.uniform_cage(body, voxel * 1.2)
    images = bake.images(spec["texture_px"])
    body.data.materials.append(bake.runtime_material(images))
    images = bake.bake_maps(body, [sculpt], cage, images, ao_distance=size * 0.25)
    body.active_material.name = f"{recipe['id']} stone"
    for obj in (sculpt, cage):
        bpy.data.objects.remove(obj)
    body.parent = root
    # Collapse every level before the first export: evaluating the depsgraph after a glTF
    # export stalls background Blender once a spare mesh copy exists.
    base = body.data.copy()
    levels = [body]
    for lod, target in enumerate(triangles[1:], start=1):
        level = _collapse(f"{recipe['id']}_lod{lod}", base, target, None, f"{recipe['id']} LOD{lod}")
        maps = _level_images(images, spec["texture_px"] >> lod, f"{recipe['id']}_lod{lod}")
        material = bake.runtime_material(maps)
        material.name = f"{recipe['id']} stone lod{lod}"
        level.data.materials[0] = material
        levels.append(level)
    # Only the exported level hangs under the root: the exporter follows the root's children.
    collection = bpy.context.collection
    for level in levels[1:]:
        collection.objects.unlink(level)
    applied = None
    for lod, level in enumerate(levels):
        if lod:
            previous = levels[lod - 1]
            previous.parent = None
            collection.objects.unlink(previous)
            collection.objects.link(level)
            level.parent = root
        settings = export_glb(out_dir / f"lod{lod}.glb", EXPORT)
        applied = applied or settings
    return applied


BUILDERS = {template_name(form): build for form in SPECS}
