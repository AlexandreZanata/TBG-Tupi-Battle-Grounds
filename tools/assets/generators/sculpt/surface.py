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


def field_mesh(name, prims, voxel):
    """Polygonize the zero level of the primitives' smooth union."""
    grid, origin = sdf.evaluate(prims, voxel)
    volume = openvdb.FloatGrid(background=float(grid.max()))
    volume.copyFromArray(grid, ijk=(0, 0, 0), tolerance=0.0)
    volume.transform = openvdb.createLinearTransform(voxelSize=voxel)
    points, triangles, quads = volume.convertToPolygons(isovalue=0.0, adaptivity=0.0)
    points = np.asarray(points, dtype=np.float64) + origin
    mesh = _mesh_from_arrays(name, points, np.asarray(quads), np.asarray(triangles))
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
