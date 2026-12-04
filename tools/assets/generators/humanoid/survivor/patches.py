"""Shared quad patches for the pilot. Skin weights and UV coordinates belong to the construction rings."""

from math import cos, sin, tau
import bpy
from mathutils import Vector

# Atlas coordinates are in a unit square. The left half holds the original SDF projection.
TILES = {
    "face": (0.503, 0.502, 0.997, 0.997),
    "skin": (0.503, 0.378, 0.558, 0.496),
    "vermilion": (0.562, 0.378, 0.592, 0.496),
    "oral_cavity": (0.596, 0.378, 0.623, 0.496),
    "lid": (0.503, 0.251, 0.623, 0.371),
    "ear": (0.627, 0.251, 0.746, 0.496),
    "lips": (0.752, 0.376, 0.874, 0.496),
    "eye": (0.878, 0.376, 0.997, 0.496),
    "iris": (0.752, 0.251, 0.874, 0.370),
    "brow": (0.878, 0.251, 0.997, 0.370),
    "hair": (0.503, 0.003, 0.623, 0.246),
    "cloth": (0.627, 0.003, 0.746, 0.246),
    "leather": (0.752, 0.003, 0.874, 0.246),
    "trim": (0.878, 0.003, 0.997, 0.122),
    "metal": (0.878, 0.128, 0.997, 0.246),
}


class Patches:
    def __init__(self, detail=1):
        self.vertices, self.skin, self.faces, self.uv = [], [], [], []
        self.detail = detail
        self.filament_faces = set()

    def point(self, xyz, skin):
        self.vertices.append(Vector(xyz))
        self.skin.append([(skin, 1.0)] if isinstance(skin, str) else skin)
        return len(self.vertices) - 1

    def polygon(self, indices, tex, uv):
        if tex == "filaments":
            self.filament_faces.add(len(self.faces))
            self.faces.append(indices)
            self.uv.append(uv)
            return
        x0, y0, x1, y1 = TILES["lips" if tex in ("field_canvas", "straw") else tex]
        self.faces.append(indices)
        self.uv.append([(x0 + u * (x1 - x0), y0 + v * (y1 - y0)) for u, v in uv])

    def grid(self, rings, tex, reverse=False, wrap=True, omit=None):
        """Closed rings keep a seam only in UV space. Open face patches keep their boundary."""
        n = len(rings[0])
        across = n if wrap else n - 1
        for j, (a, b) in enumerate(zip(rings, rings[1:])):
            for i in range(across):
                if omit and (j, i) in omit:
                    continue
                k = (i + 1) % n
                u = i / across
                v = j / (len(rings) - 1)
                coords = [
                    (u, v),
                    ((i + 1) / across, v),
                    ((i + 1) / across, (j + 1) / (len(rings) - 1)),
                    (u, (j + 1) / (len(rings) - 1)),
                ]
                verts = [a[i], a[k], b[k], b[i]]
                self.polygon(verts[::-1] if reverse else verts, tex, coords[::-1] if reverse else coords)

    def cap(self, ring, tex, flip):
        n = len(ring)
        uv = [(0.5 + 0.47 * cos(i * tau / n), 0.5 + 0.47 * sin(i * tau / n)) for i in range(n)]
        self.polygon(ring[::-1] if flip else ring, tex, uv[::-1] if flip else uv)

    def tube(self, profiles, tex, steps=8, axis=(0, 1, 0), caps=True):
        """Sweep elliptical sections along a feature or limb. Each cross section owns its joint blend."""
        n = steps * self.detail
        rings = []
        for j, (center, width, depth, skin) in enumerate(profiles):
            center = Vector(center)
            tangent = (
                Vector(profiles[min(j + 1, len(profiles) - 1)][0]) - Vector(profiles[max(j - 1, 0)][0])
            ).normalized()
            broad = Vector(axis)
            broad = (broad - tangent * tangent.dot(broad)).normalized()
            normal = tangent.cross(broad).normalized()
            rings.append(
                [
                    self.point(
                        center + broad * (width * cos(tau * i / n)) + normal * (depth * sin(tau * i / n)),
                        skin,
                    )
                    for i in range(n)
                ]
            )
        self.grid(rings, tex)
        if caps:
            self.cap(rings[0], tex, True)
            self.cap(rings[-1], tex, False)

    def close_boundaries(self):
        """Give eyelids, garment hems and relief overlays a hidden back, keeping their authored UVs."""
        edges = {}
        for face, uv in zip(self.faces, self.uv):
            for i, a in enumerate(face):
                b = face[(i + 1) % len(face)]
                if (b, a) in edges:
                    edges.pop((b, a))
                else:
                    edges[a, b] = (uv[i], uv[(i + 1) % len(face)])
        following = {a: b for a, b in edges}
        while following:
            start = next(iter(following))
            v = start
            loop = []
            while v in following:
                loop.append(v)
                v = following.pop(v)
            if v != start or len(loop) < 3:
                raise ValueError("A surface border is not a closed ring")
            pts = [self.vertices[i] for i in loop]
            center = sum(pts, Vector()) / len(pts)
            norm = sum(
                ((a - center).cross(b - center) for a, b in zip(pts, pts[1:] + pts[:1])), Vector()
            ).normalized()
            weights = {}
            for i in loop:
                for joint, amount in self.skin[i]:
                    weights[joint] = weights.get(joint, 0.0) + amount
            kept = sorted(weights.items(), key=lambda item: -item[1])[:4]
            total = sum(value for _, value in kept)
            mid = self.point(center - norm * 0.002, [(joint, value / total) for joint, value in kept])
            for a, b in zip(loop, loop[1:] + loop[:1]):
                uv_a, uv_b = edges[a, b]
                self.faces.append([b, a, mid])
                self.uv.append([uv_b, uv_a, ((uv_a[0] + uv_b[0]) / 2, uv_a[1] + 0.0005)])

    def object(self):
        mesh = bpy.data.meshes.new("Articulated survivor loops")
        mesh.from_pydata(self.vertices, [], self.faces)
        mesh.update()
        uv = mesh.uv_layers.new(name="UVMap")
        for face, coords in zip(mesh.polygons, self.uv):
            face.use_smooth = True
            face.material_index = int(face.index in self.filament_faces)
            for li, point in zip(face.loop_indices, coords):
                uv.data[li].uv = point
        # Blender's tangent exporter requires triangulated concave caps and a consistent normal basis.
        import bmesh

        bm = bmesh.new()
        bm.from_mesh(mesh)
        bmesh.ops.triangulate(bm, faces=list(bm.faces))
        bm.to_mesh(mesh)
        bm.free()
        obj = bpy.data.objects.new("Survivor details", mesh)
        bpy.context.collection.objects.link(obj)
        return obj
