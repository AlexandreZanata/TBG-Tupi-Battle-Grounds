"""Independent exported topology and atlas checks for the AF03 family."""

from collections import defaultdict
import hashlib
import json
import math

# Blender packs the AF03 atlas on a pixel grid. Integer comparisons keep
# triangle pairs sharing an edge from being mistaken for overlaps.
UV_GRID = 1024


def inspect(glb):
    topology = []
    findings = []
    for mesh in glb.doc.get("meshes", []):
        for primitive in mesh.get("primitives", []):
            if "indices" not in primitive or any(name not in primitive.get("attributes", {})
                                                  for name in ("POSITION", "TEXCOORD_0")):
                continue
            triangles, welds = _triangles(glb, primitive)
            if _contains_overlap(triangles):
                findings.append("the baked UV islands overlap or contain zero-area triangles")
            topology.extend(sorted((uv, welds[index]) for uv, index in triangle)
                            for triangle in triangles)
    signature = hashlib.sha256(json.dumps(sorted(topology), separators=(",", ":")).encode()).hexdigest()
    return signature, findings


def _triangles(glb, primitive):
    attributes = primitive["attributes"]
    points = glb.accessor(attributes["POSITION"])
    uvs = [tuple(round(value * UV_GRID) for value in uv)
           for uv in glb.accessor(attributes["TEXCOORD_0"])]
    vertices = [tuple(round(coord, 5) for coord in point) for point in points]
    seam_id = {}
    for point, uv in zip(vertices, uvs):
        seam_id[point] = min(seam_id.get(point, uv), uv)
    indices = glb.accessor(primitive["indices"])
    triangles = [[(uvs[index], index) for index in indices[start:start + 3]]
                 for start in range(0, len(indices) - 2, 3)]
    return triangles, [seam_id[point] for point in vertices]


def _contains_overlap(triangles):
    bins = defaultdict(list)
    for tri in triangles:
        points = [uv for uv, _ in tri]
        if _area(points) == 0:
            return True
        columns, rows = zip(*points)
        size = 32
        cells = [(x, y)
                 for x in range(math.floor(min(columns) / size), math.floor(max(columns) / size) + 1)
                 for y in range(math.floor(min(rows) / size), math.floor(max(rows) / size) + 1)]
        for cell in cells:
            if any(_overlaps(points, other) for other in bins[cell]):
                return True
            bins[cell].append(points)
    return False


def _area(points):
    (ax, ay), (bx, by), (cx, cy) = points
    return (bx - ax) * (cy - ay) - (by - ay) * (cx - ax)


def _overlaps(first, second):
    """Use six edge normals as separating axes, counting interior overlap only."""
    for points in (first, second):
        for (x, y), (x_next, y_next) in zip(points, points[1:] + points[:1]):
            dx, dy = x_next - x, y_next - y
            a = [dx * py - dy * px for px, py in first]
            b = [dx * py - dy * px for px, py in second]
            if max(a) <= min(b) or max(b) <= min(a):
                return False
    return True
