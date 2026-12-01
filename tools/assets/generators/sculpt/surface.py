"""Turn the anatomical distance field into Blender meshes (high and runtime).

OpenVDB, bundled with Blender, extracts a closed quad surface from the numpy
field. The high-poly sculpt never leaves Blender; the runtime mesh is a
symmetric collapse-decimation of the same surface (ART-003, ART-010).
"""

import bmesh
import bpy
import numpy as np
import openvdb

from . import sdf


def _mesh_from_arrays(name, points, quads, triangles=None):
    mesh = bpy.data.meshes.new(name)
    faces = [tuple(face) for face in quads.tolist()]
    if triangles is not None and len(triangles):
        faces += [tuple(face) for face in triangles.tolist()]
    mesh.from_pydata(points.tolist(), [], faces)
    mesh.validate(clean_customdata=False)
    return mesh


def _taubin_smooth(points, quads, triangles, iterations=4, lam=0.45, mu=-0.47):
    """Volume-preserving Taubin smoothing to remove OpenVDB voxel stair-stepping."""
    if iterations <= 0 or len(points) == 0:
        return points
    edges = []
    if len(quads):
        q = np.asarray(quads, dtype=np.int64)
        edges.append(np.concatenate([q[:, [0, 1]], q[:, [1, 2]], q[:, [2, 3]], q[:, [3, 0]]], axis=0))
    if triangles is not None and len(triangles):
        t = np.asarray(triangles, dtype=np.int64)
        edges.append(np.concatenate([t[:, [0, 1]], t[:, [1, 2]], t[:, [2, 0]]], axis=0))
    if not edges:
        return points
    pairs = np.concatenate(edges, axis=0)
    # Build undirected unique neighbor pairs so vertex degree is exact.
    lo = np.minimum(pairs[:, 0], pairs[:, 1])
    hi = np.maximum(pairs[:, 0], pairs[:, 1])
    packed = lo * len(points) + hi
    _, unique_idx = np.unique(packed, return_index=True)
    u = lo[unique_idx]
    v = hi[unique_idx]
    src = np.concatenate([u, v])
    dst = np.concatenate([v, u])
    deg = np.bincount(src, minlength=len(points)).astype(np.float64)
    inv_deg = np.where(deg > 0.0, 1.0 / np.maximum(deg, 1.0), 0.0)[:, None]
    pts = points.copy()
    for _ in range(iterations):
        for weight in (lam, mu):
            acc = np.zeros_like(pts)
            np.add.at(acc, src, pts[dst])
            avg = acc * inv_deg
            pts = pts + weight * (avg - pts)
    return pts


def field_mesh(name, prims, voxel, smooth=4):
    """Polygonize the zero level of the primitives' smooth union."""
    grid, origin = sdf.evaluate(prims, voxel)
    volume = openvdb.FloatGrid(background=float(grid.max()))
    volume.copyFromArray(grid, ijk=(0, 0, 0), tolerance=0.0)
    volume.transform = openvdb.createLinearTransform(voxelSize=voxel)
    points, triangles, quads = volume.convertToPolygons(isovalue=0.0, adaptivity=0.0)
    points = np.asarray(points, dtype=np.float64) + origin
    quads_arr = np.asarray(quads)
    tris_arr = np.asarray(triangles)
    if smooth > 0:
        points = _taubin_smooth(points, quads_arr, tris_arr, iterations=smooth)
    mesh = _mesh_from_arrays(name, points, quads_arr, tris_arr)
    data = bmesh.new()
    data.from_mesh(mesh)
    bmesh.ops.recalc_face_normals(data, faces=list(data.faces))
    data.to_mesh(mesh)
    data.free()
    return mesh


def link(name, mesh, parent=None):
    obj = bpy.data.objects.new(name, mesh)
    bpy.context.collection.objects.link(obj)
    if parent is not None:
        obj.parent = parent
    return obj


def apply_modifiers(obj):
    """Evaluate the modifier stack into the object's own mesh."""
    depsgraph = bpy.context.evaluated_depsgraph_get()
    evaluated = obj.evaluated_get(depsgraph)
    mesh = bpy.data.meshes.new_from_object(evaluated, preserve_all_data_layers=True, depsgraph=depsgraph)
    old = obj.data
    obj.modifiers.clear()
    obj.data = mesh
    bpy.data.meshes.remove(old)


def decimate(obj, triangles):
    """Symmetric collapse to a triangle target; the quadric error keeps curvature."""
    current = sum(len(poly.vertices) - 2 for poly in obj.data.polygons)
    modifier = obj.modifiers.new("runtime_budget", "DECIMATE")
    modifier.decimate_type = "COLLAPSE"
    modifier.ratio = min(1.0, triangles / current)
    modifier.use_symmetry = True
    modifier.symmetry_axis = "X"
    modifier.use_collapse_triangulate = True
    apply_modifiers(obj)


def triangle_count(obj):
    return sum(len(poly.vertices) - 2 for poly in obj.data.polygons)
