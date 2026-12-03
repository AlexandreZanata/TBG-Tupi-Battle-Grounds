"""Keep complete architectural shells at distance; discarded hardware cannot open holes."""

import bmesh
from mathutils import Vector


def reduce_detail(mesh, level):
    remaining = set(mesh.faces)
    shells = []
    while remaining:
        first = remaining.pop()
        todo = [first]
        faces = [first]
        while todo:
            face = todo.pop()
            for edge in face.edges:
                for neighbor in edge.link_faces:
                    if neighbor in remaining:
                        remaining.remove(neighbor)
                        todo.append(neighbor)
                        faces.append(neighbor)
        coords = [v.co for f in faces for v in f.verts]
        low = Vector([min(p[i] for p in coords) for i in range(3)])
        high = Vector([max(p[i] for p in coords) for i in range(3)])
        scores = sorted(high - low, reverse=True)
        # Keep rafters and broad roof membranes ahead of bolts, rope wraps and barrel hoops.
        shells.append((scores[0] * (0.22 + scores[1]), min(f.index for f in faces), faces))
    budget = min((4000, 1540)[level - 1], int(len(mesh.faces) * (0.62 if level == 1 else 0.30)))
    removed = []
    used = 0
    for _, __, faces in sorted(shells, key=lambda s: (-s[0], s[1])):
        if used + len(faces) <= budget:
            used += len(faces)
        else:
            removed.extend(faces)
    bmesh.ops.delete(mesh, geom=removed, context="FACES")
