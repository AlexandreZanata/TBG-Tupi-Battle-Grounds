"""Merge parts into one skinned, painted mesh and export each LOD level (ART-010, ART-011).

A species builder supplies, per LOD, its parts, an atlas layout and region
painters. The armature and its clips are built once; each level binds its
own mesh to the same rig, exports `lod<N>.glb` and is removed again, so all
levels share joints and animations exactly.
"""

import bpy
import numpy as np

from exporters.gltf import export_glb

from . import geometry, paint, rig


class Level:
    """What one LOD contributes: parts, atlas size, region rects and painters.

    `painters` maps a region to ("planar", fn(u, v) -> (rgba, rough)) or
    ("projected", fn(points, normals) -> (rgba, rough)). Every region a face
    names must have a rect; regions without a painter stay transparent.
    Parts are authored at the reference size; `scale` sizes the shipped mesh
    (painters always see reference-space positions).
    """

    def __init__(self, parts, size, layout, painters, alpha_cutoff=None, scale=1.0):
        self.parts = parts
        self.scale = scale
        self.size = size
        self.layout = layout
        self.painters = painters
        self.alpha_cutoff = alpha_cutoff


def _vertex_normals(verts, tris):
    normals = np.zeros_like(verts)
    corners = verts[tris]
    face = np.cross(corners[:, 1] - corners[:, 0], corners[:, 2] - corners[:, 0])
    for k in range(3):
        np.add.at(normals, tris[:, k], face)
    return normals / np.maximum(np.linalg.norm(normals, axis=1, keepdims=True), 1e-12)


def mesh_object(level, name, label):
    """Build the Blender mesh for one level; returns (object, weights)."""
    verts, weights, tris, local_uv, regions, smooth = geometry.stack(level.parts)
    rects = {key: paint.shrink(rect, level.size) for key, rect in level.layout.items()}
    atlas_uv = np.zeros_like(local_uv)
    region_array = np.array(regions)
    for key in set(regions):
        mask = region_array == key
        atlas_uv[mask] = rects[key].map(local_uv[mask])
    atlas = paint.Atlas(level.size)
    normals = _vertex_normals(verts, tris)
    for key, (kind, painter) in level.painters.items():
        if kind == "planar":
            atlas.paint_planar(level.layout[key], painter)
        else:
            mask = region_array == key
            atlas.paint_projected(level.layout[key], atlas_uv[mask], verts[tris[mask]], normals[tris[mask]], painter)
    mesh = bpy.data.meshes.new(name)
    mesh.from_pydata((verts * level.scale).tolist(), [], tris.tolist())
    layer = mesh.uv_layers.new(name="UVMap")
    layer.data.foreach_set("uv", atlas_uv.reshape(-1).astype(np.float32))
    mesh.polygons.foreach_set("use_smooth", smooth)
    if mesh.validate(clean_customdata=False) or len(mesh.polygons) != len(tris):
        raise RuntimeError(f"{name}: mesh validation changed the generated topology")
    mesh.materials.append(paint.material(atlas, label, level.alpha_cutoff))
    obj = bpy.data.objects.new(name, mesh)
    bpy.context.collection.objects.link(obj)
    return obj, weights, atlas


def export_levels(armature, levels, out_dir, label, mesh_name="fauna_body", overrides=None, keep_atlas=None):
    """Export each level as lod<N>.glb; return the lod0 export settings."""
    applied = None
    for index, level in enumerate(levels):
        obj, weights, atlas = mesh_object(level, mesh_name, label)
        rig.bind(obj, armature, weights, label)
        if keep_atlas is not None:
            keep_atlas[index] = atlas
        settings = export_glb(out_dir / f"lod{index}.glb", overrides)
        if applied is None:
            applied = settings
        material = obj.active_material
        mesh = obj.data
        bpy.data.objects.remove(obj)
        bpy.data.meshes.remove(mesh)
        for node in material.node_tree.nodes:
            if node.type == "TEX_IMAGE" and node.image is not None:
                bpy.data.images.remove(node.image)
        bpy.data.materials.remove(material)
    return applied
