"""Remove collapsed duplicate facets from the field reduction and vanishing distant detail shells."""

from collections import defaultdict

import bmesh


def clean_body(mesh):
    bm = bmesh.new()
    bm.from_mesh(mesh)
    bm.verts.index_update()
    coincident = defaultdict(list)
    for face in bm.faces:
        coincident[tuple(sorted(vertex.index for vertex in face.verts))].append(face)
    fins = [face for group in coincident.values() if len(group) > 1 for face in group]
    if fins:
        # Voxel isosurfaces can collapse to a coincident front and back pair at the clavicle midline.
        bmesh.ops.delete(bm, geom=fins, context="FACES")
    bm.to_mesh(mesh)
    bm.free()
    mesh.validate(clean_customdata=False)


def omit_nails(bm):
    # Nails use the cartilage pigment tile at the rested hands. They are subpixel at LOD1.
    uv = bm.loops.layers.uv.active
    nails = [
        face
        for face in bm.faces
        if abs(face.calc_center_median().x) > 0.32
        and all(0.626 < loop[uv].uv.x < 0.747 and 0.25 < loop[uv].uv.y < 0.497 for loop in face.loops)
    ]
    if nails:
        bmesh.ops.delete(bm, geom=nails, context="FACES")


def clean_distant(mesh):
    bm = bmesh.new()
    bm.from_mesh(mesh)
    unvisited = set(bm.verts)
    remove = []
    while unvisited:
        component = {unvisited.pop()}
        pending = list(component)
        while pending:
            for edge in pending.pop().link_edges:
                for vertex in edge.verts:
                    if vertex in unvisited:
                        unvisited.remove(vertex)
                        component.add(vertex)
                        pending.append(vertex)
        # Nails and stitched relief that collapse to an open sliver no longer contribute to the distant silhouette.
        if len(component) < 35 and any(
            not edge.is_manifold for vert in component for edge in vert.link_edges
        ):
            remove.extend(component)
    if remove:
        bmesh.ops.delete(bm, geom=remove, context="VERTS")
    bm.to_mesh(mesh)
    bm.free()
