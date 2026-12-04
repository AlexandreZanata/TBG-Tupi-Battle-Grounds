"""ENV03 vegetation contract: woody/canopy primitives, `wind` UV, material extras and LOD export.

Every forest vegetation GLB carries two primitives at most: a woody one (roots, main
trunk, structural branches; never camera-faded) and a canopy one (secondary branches,
twigs, foliage). Each vertex stores a bend weight (0 at roots and the lower trunk,
1 at crown extremities) and a flutter weight (1 at leaf tips) in the second UV map
`wind` (`TEXCOORD_1`). Materials carry `tbg_parts`, `tbg_wind` and, on the woody
material of trees, `tbg_trunk_radius_m` / `tbg_trunk_height_m` as glTF extras.
"""

from math import cos, pi, sin, tau

import bmesh
import bpy
from mathutils import Vector

from exporters.gltf import export_glb

WOODY = 0
CANOPY = 1
WOODY_PARTS = "roots,main_trunk,structural_branches"
CANOPY_PARTS = "secondary_branches,twigs,foliage"
# Normal-mapped vegetation ships tangents; extras carry the ENV03 material metadata.
EXPORT = {"export_tangents": True, "export_extras": True}
UP = Vector((0.0, 0.0, 1.0))


def frame(axis):
    """Two unit vectors orthogonal to `axis` (stable for near-vertical axes)."""
    ax = axis.normalized()
    ref = UP if abs(ax.z) < 0.92 else Vector((1.0, 0.0, 0.0))
    u = ref.cross(ax).normalized()
    return u, ax.cross(u).normalized()


class PlantMesh:
    """One bmesh for a whole plant: faces carry material 0 (woody) or 1 (canopy).

    Per vertex it records `reach` (path length from the ground, later mapped to the bend
    weight), `flutter`, and an optional normal pivot that bends foliage normals outward.
    """

    def __init__(self):
        self.bm = bmesh.new()
        self.uv = self.bm.loops.layers.uv.new("UVMap")
        self.reach = self.bm.verts.layers.float.new("tbg_reach")
        self.flutter = self.bm.verts.layers.float.new("tbg_flutter")
        self.pivot = self.bm.verts.layers.float_vector.new("tbg_pivot")
        self.pivot_mix = self.bm.verts.layers.float.new("tbg_pivot_mix")
        self.material = WOODY
        self._serial = 0

    def _nudge(self):
        # Sub-millimetre offsets keep coincident attachment points of separate shells unwelded.
        self._serial += 1
        k = self._serial
        return Vector((((k * 37) % 19 - 9) * 0.00013, ((k * 53) % 19 - 9) * 0.00013, ((k * 71) % 19 - 9) * 0.00013))

    def _vert(self, co, reach, flutter=0.0, pivot=None, mix=0.0):
        vert = self.bm.verts.new(co)
        vert[self.reach] = reach
        vert[self.flutter] = flutter
        if pivot is not None:
            vert[self.pivot] = pivot
            vert[self.pivot_mix] = mix
        return vert

    def _face(self, verts, uvs):
        face = self.bm.faces.new(verts)
        face.material_index = self.material
        for loop, uv in zip(face.loops, uvs):
            loop[self.uv].uv = uv
        return face

    def tube(self, points, radii, sides, regions, reach, tile_len, wraps=1, profile=None, cap=None,
             flutter=0.0, collar=0.0, reach_rate=1.0, along_u=False):
        """Closed tube along a polyline with parallel-transport frames.

        `regions` lists texture areas (u0, v0, u1, v1) that tile in both directions, one per tile
        along the tube (the last repeats). The tube wraps a tile `wraps` times around and repeats
        it every `tile_len` metres, with rings snapped so every face stays inside one tile;
        `along_u` runs the length along U instead of V. `reach` is the path length at the first
        point and grows by `reach_rate` per metre (0 keeps roots still). `profile(angle, t)`
        scales the radius (flutes, lobes, irregularity); `cap` is (u, v, radius) of an end-grain
        disc for both ends, else the region centre.
        """
        pts = [Vector(p) for p in points]
        if len(pts) < 2 or (pts[-1] - pts[0]).length < 1e-4:
            return
        nudge = self._nudge()
        lengths = [0.0]
        for a, b in zip(pts, pts[1:]):
            lengths.append(lengths[-1] + (b - a).length)
        total = lengths[-1]
        tiles = max(1, round(total / max(tile_len, 1e-3)))
        per_tile = max(1, round((len(pts) - 1) / tiles))
        segs = tiles * per_tile
        samples = [_sample(pts, radii, lengths, total * s / segs) for s in range(segs + 1)]
        tangent = (samples[1][0] - samples[0][0]).normalized()
        side_u, side_v = frame(tangent)
        rings = []
        for s, (center, radius) in enumerate(samples):
            t = s / segs
            if 0 < s < segs:
                ahead = (samples[s + 1][0] - samples[s - 1][0]).normalized()
            else:
                ahead = (samples[min(s + 1, segs)][0] - samples[max(s - 1, 0)][0]).normalized()
            side_u = (side_u - ahead * side_u.dot(ahead)).normalized()
            side_v = ahead.cross(side_u).normalized()
            grow = 1.0 + collar * max(0.0, 1.0 - t * segs / 1.5) if collar else 1.0
            ring = []
            for k in range(sides):
                angle = tau * k / sides
                scale = profile(angle, t) if profile else 1.0
                offset = (side_u * cos(angle) + side_v * sin(angle)) * (radius * scale * grow)
                ring.append(self._vert(center + offset + nudge, reach + total * t * reach_rate, flutter))
            rings.append(ring)
        per_wrap = sides // wraps
        for s in range(segs):
            u0, v0, u1, v1 = regions[min(s // per_tile, len(regions) - 1)]
            la, lb = (s % per_tile) / per_tile, (s % per_tile + 1) / per_tile
            for k in range(sides):
                kn = (k + 1) % sides
                ga, gb = (k % per_wrap) / per_wrap, (k % per_wrap + 1) / per_wrap
                if along_u:
                    corners = ((la, ga), (la, gb), (lb, gb), (lb, ga))
                else:
                    corners = ((ga, la), (gb, la), (gb, lb), (ga, lb))
                self._face((rings[s][k], rings[s][kn], rings[s + 1][kn], rings[s + 1][k]),
                           tuple((u0 + (u1 - u0) * a, v0 + (v1 - v0) * b) for a, b in corners))
        u0, v0, u1, v1 = regions[0]
        cu, cv, cr = cap if cap else ((u0 + u1) * 0.5, (v0 + v1) * 0.5, 0.0)
        for ring, flip in ((rings[0], True), (rings[-1], False)):
            ks = list(range(sides))[::-1] if flip else list(range(sides))
            self._face([ring[k] for k in ks],
                       [(cu + cr * cos(tau * k / sides), cv + cr * sin(tau * k / sides)) for k in ks])

    def card(self, origin, fwd, side, length, width, region, reach, arch=0.2, cup=0.08, twist=0.0,
             curl=0.0, thickness=0.004, nu=2, nv=2, pivot=None, pivot_mix=0.0, flutter_gain=1.0,
             taper=0.0, back_region=None):
        """Closed, cupped, arching foliage card (outward-wound thin shell, ART-003-I01).

        Flutter rises from 0 at the attachment to `flutter_gain` at the tip; reach grows with
        the card length so bend keeps rising toward leaf tips. `twist` rolls the card around
        its length, `curl` bends the tip sideways and `taper` narrows the far end. `back_region`
        maps the underside to another area with the same silhouette (pale leaf undersides).
        """
        f = Vector(fwd).normalized()
        s = Vector(side)
        s = (s - f * s.dot(f)).normalized()
        normal = f.cross(s).normalized()
        orig = Vector(origin) + self._nudge()
        u0, v0, u1, v1 = region
        b0, c0, b1, c1 = back_region or region
        half = thickness * 0.5
        top, bottom, uvs, back = [], [], [], []
        for j in range(nv + 1):
            tv = j / nv
            droop = arch * length * (sin(pi * tv) * 0.55 - tv * tv * 0.82)
            roll = twist * tv
            s_j = s * cos(roll) + normal * sin(roll)
            n_j = normal * cos(roll) - s * sin(roll)
            w_j = width * (1.0 - taper * tv)
            row_t, row_b, row_uv, row_back = [], [], [], []
            for i in range(nu + 1):
                tu = i / nu
                su = (tu - 0.5) * 2.0
                lift = cup * width * (1.0 - su * su)
                bend_side = curl * length * tv * tv
                pt = orig + f * (tv * length) + s_j * (su * w_j * 0.5 + bend_side) + n_j * (droop + lift)
                flut = min(1.0, flutter_gain * tv ** 0.85)
                r = reach + tv * length
                row_t.append(self._vert(pt + n_j * half, r, flut, pivot, pivot_mix))
                row_b.append(self._vert(pt - n_j * half, r, flut, pivot, pivot_mix))
                row_uv.append((u0 + (u1 - u0) * tu, v0 + (v1 - v0) * tv))
                row_back.append((b0 + (b1 - b0) * tu, c0 + (c1 - c0) * tv))
            top.append(row_t)
            bottom.append(row_b)
            uvs.append(row_uv)
            back.append(row_back)
        for j in range(nv):
            for i in range(nu):
                self._face((top[j][i], top[j][i + 1], top[j + 1][i + 1], top[j + 1][i]),
                           (uvs[j][i], uvs[j][i + 1], uvs[j + 1][i + 1], uvs[j + 1][i]))
                self._face((bottom[j][i], bottom[j + 1][i], bottom[j + 1][i + 1], bottom[j][i + 1]),
                           (back[j][i], back[j + 1][i], back[j + 1][i + 1], back[j][i + 1]))
        for i in range(nu):
            self._face((bottom[0][i], bottom[0][i + 1], top[0][i + 1], top[0][i]),
                       (uvs[0][i], uvs[0][i + 1], uvs[0][i + 1], uvs[0][i]))
            self._face((top[nv][i], top[nv][i + 1], bottom[nv][i + 1], bottom[nv][i]),
                       (uvs[nv][i], uvs[nv][i + 1], uvs[nv][i + 1], uvs[nv][i]))
        for j in range(nv):
            self._face((top[j][0], top[j + 1][0], bottom[j + 1][0], bottom[j][0]),
                       (uvs[j][0], uvs[j + 1][0], uvs[j + 1][0], uvs[j][0]))
            self._face((bottom[j][nu], bottom[j + 1][nu], top[j + 1][nu], top[j][nu]),
                       (uvs[j][nu], uvs[j + 1][nu], uvs[j + 1][nu], uvs[j][nu]))


def _sample(points, radii, lengths, at):
    """Position and radius at path length `at` along a polyline."""
    for i in range(len(points) - 1):
        if at <= lengths[i + 1] or i == len(points) - 2:
            span = max(lengths[i + 1] - lengths[i], 1e-9)
            t = min(max((at - lengths[i]) / span, 0.0), 1.0)
            return points[i].lerp(points[i + 1], t), radii[i] + (radii[i + 1] - radii[i]) * t
    return points[-1], radii[-1]


def _wind_values(plant, still_reach, full_reach, gamma):
    """Bend from path length: exactly 0 up to `still_reach`, 1 at `full_reach`."""
    span = max(full_reach - still_reach, 1e-6)
    values = {}
    for vert in plant.bm.verts:
        bend = min(1.0, max(0.0, (vert[plant.reach] - still_reach) / span)) ** gamma
        values[vert.index] = (bend, min(1.0, max(0.0, vert[plant.flutter])))
    return values


def assemble(name, plant, materials, still_reach, full_reach=None, gamma=1.4, bent_normals=True):
    """Turn a PlantMesh into the exported object: material slots, `wind` UV, custom normals."""
    bm = plant.bm
    bmesh.ops.recalc_face_normals(bm, faces=list(bm.faces))
    bmesh.ops.triangulate(bm, faces=list(bm.faces), quad_method="FIXED", ngon_method="EAR_CLIP")
    bm.verts.index_update()
    if full_reach is None:
        full_reach = max(vert[plant.reach] for vert in bm.verts)
    wind = _wind_values(plant, still_reach, full_reach, gamma)
    pivots = {vert.index: (Vector(vert[plant.pivot]), vert[plant.pivot_mix]) for vert in bm.verts}
    mesh = bpy.data.meshes.new(f"{name}_mesh")
    bm.to_mesh(mesh)
    bm.free()
    for material in materials:
        mesh.materials.append(material)
    layer = mesh.uv_layers.new(name="wind")
    for loop in mesh.loops:
        bend, flutter = wind[loop.vertex_index]
        # The glTF exporter stores V as 1 - v; author 1 - flutter so TEXCOORD_1.y == flutter.
        layer.data[loop.index].uv = (bend, 1.0 - flutter)
    mesh.uv_layers.active = mesh.uv_layers["UVMap"]
    mesh.uv_layers["UVMap"].active_render = True
    for attribute in ("tbg_reach", "tbg_flutter", "tbg_pivot", "tbg_pivot_mix"):
        if attribute in mesh.attributes:
            mesh.attributes.remove(mesh.attributes[attribute])
    for poly in mesh.polygons:
        poly.use_smooth = True
    if bent_normals:
        _bend_normals(mesh, pivots)
    body = bpy.data.objects.new(name, mesh)
    root = bpy.data.objects.new("asset_root", None)
    for obj in (root, body):
        bpy.context.collection.objects.link(obj)
    body.parent = root
    return body


def _bend_normals(mesh, pivots):
    """Blend foliage vertex normals toward the cluster pivot direction (soft volumetric crowns).

    One normal per vertex keeps the exported vertex count low (no per-face splits).
    """
    normals = []
    bent_any = False
    for vert in mesh.vertices:
        pivot, mix = pivots[vert.index]
        radial = Vector(vert.co) - pivot
        if mix <= 0.0 or radial.length < 1e-6:
            normals.append(tuple(vert.normal))
            continue
        bent = Vector(vert.normal) * (1.0 - mix) + radial.normalized() * mix
        normals.append(tuple(bent.normalized() if bent.length > 1e-3 else radial.normalized()))
        bent_any = True
    if bent_any:
        mesh.normals_split_custom_set_from_vertices(normals)


def tag(material, parts, wind, trunk_radius=None, trunk_height=None):
    """Attach ENV03 metadata exported as glTF material extras."""
    material["tbg_parts"] = parts
    material["tbg_wind"] = wind
    if trunk_radius is not None:
        material["tbg_trunk_radius_m"] = round(float(trunk_radius), 3)
        material["tbg_trunk_height_m"] = round(float(trunk_height), 3)
    return material


def clear_objects():
    """Drop exported objects and meshes but keep materials and packed images for the next LOD."""
    for obj in list(bpy.data.objects):
        bpy.data.objects.remove(obj, do_unlink=True)
    for mesh in list(bpy.data.meshes):
        if mesh.users == 0:
            bpy.data.meshes.remove(mesh)


def export_chain(out_dir, build_level, levels):
    """Build and export lod0..lodN with shared materials; return the lod0 export settings."""
    applied = None
    for lod in range(levels):
        clear_objects()
        build_level(lod)
        settings = export_glb(out_dir / f"lod{lod}.glb", EXPORT)
        applied = applied or settings
    return applied
