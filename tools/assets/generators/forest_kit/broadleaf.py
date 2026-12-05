"""Build prehistoric South American buttressed broadleaf rainforest trees (ENV04).

Two single-sided glTF materials (within ART-010 environment budget):
  0. OPAQUE 1024 px deeply furrowed mossy tropical bark (trunk, plank buttresses, gnarled boughs)
  1. MASK   1024 px botanical compound drip-tip leaf sprays on strictly closed curved 3D frond cards

LOD1 (`distant=True`) reduces branch & card subdivisions cleanly (`<= 2,600` tris, 512 px maps).
"""

from math import cos, pi, radians, sin, tan, tau
from random import Random

import bmesh
import bpy
from mathutils import Vector

from generators.sculpt import bake as sculpting_bake

from . import botanical_atlas as ba


def _ortho(axis):
    ax = axis.normalized()
    ref = Vector((0.0, 0.0, 1.0)) if abs(ax.z) < 0.92 else Vector((1.0, 0.0, 0.0))
    u = ref.cross(ax).normalized()
    v = ax.cross(u).normalized()
    return u, v


class _WoodMesh:
    """Closed manifold organic wood builder with fluted root flares and clean bark UV wrapping."""

    def __init__(self):
        self.bm = bmesh.new()
        self.uv = self.bm.loops.layers.uv.new("UVMap")
        self._idx = 0

    def _jitter(self):
        self._idx += 1
        k = self._idx
        return Vector((
            ((k * 37) % 19 - 9) * 0.00017,
            ((k * 53) % 19 - 9) * 0.00017,
            ((k * 71) % 19 - 9) * 0.00017,
        ))

    def tube(self, rings, v0=0.0, v1=1.0):
        jit = self._jitter()
        count, sides = len(rings), len(rings[0])
        verts = [[self.bm.verts.new(Vector(p) + jit) for p in ring] for ring in rings]
        for i in range(count - 1):
            ta = v0 + (v1 - v0) * (i / (count - 1))
            tb = v0 + (v1 - v0) * ((i + 1) / (count - 1))
            a, b = verts[i], verts[i + 1]
            for j in range(sides):
                k = (j + 1) % sides
                u0 = 0.01 + 0.98 * (j / sides)
                u1 = 0.01 + 0.98 * ((j + 1) / sides)
                fc = self.bm.faces.new((a[j], a[k], b[k], b[j]))
                for lp, uv in zip(fc.loops, ((u0, ta), (u1, ta), (u1, tb), (u0, tb))):
                    lp[self.uv].uv = uv
        # Seal ends strictly for closed two-manifold!
        for cap_verts, tv in ((list(reversed(verts[0])), v0), (list(verts[-1]), v1)):
            fc = self.bm.faces.new(cap_verts)
            for lp in fc.loops:
                lp[self.uv].uv = (0.5, max(0.01, min(0.99, tv)))

    def limb(self, p0, p1, r0, r1, sides=7, segs=3, crook=0.0, rng=None, v0=0.25, v1=0.95):
        a, b = Vector(p0), Vector(p1)
        vec = b - a
        if vec.length < 1e-4:
            return
        u, v = _ortho(vec)
        cd = (u * rng.uniform(-1.0, 1.0) + v * rng.uniform(-1.0, 1.0)) if rng else u
        if cd.length > 1e-4:
            cd.normalize()
        rings = []
        for s in range(segs + 1):
            t = s / segs
            rad = r0 + (r1 - r0) * t
            c = a.lerp(b, t) + cd * (sin(pi * t) * crook)
            ring = []
            for k in range(sides):
                ang = tau * k / sides
                wob = 1.0 + (rng.uniform(-0.07, 0.07) if rng else 0.0)
                ring.append(c + (u * cos(ang) + v * sin(ang)) * (rad * wob))
            rings.append(ring)
        self.tube(rings, v0=v0, v1=v1)

    def buttress_root(self, top, foot, r_top, r_foot, plank_dir, sides=6, segs=4):
        """Sweeping curved rainforest plank-buttress root arching smoothly into the soil."""
        a, b = Vector(top), Vector(foot)
        lateral = Vector(plank_dir).normalized()
        rings = []
        for s in range(segs + 1):
            t = s / segs
            # Concave sweeping arc hugging trunk then spreading horizontally into ground
            xy = a.xy.lerp(b.xy, t ** 0.78)
            z = a.z * ((1.0 - t) ** 1.55) + b.z * (t ** 1.55)
            c = Vector((xy.x, xy.y, z))
            rad_vert = r_top * (1.0 - t) + r_foot * t
            rad_lat = rad_vert * 0.42  # Characteristic flattened tropical plank buttress!
            tangent = Vector((b.x - a.x, b.y - a.y, (b.z - a.z) * (1.4 - t))).normalized()
            up_n = lateral.cross(tangent).normalized()
            ring = []
            for k in range(sides):
                ang = tau * k / sides
                ring.append(c + lateral * (cos(ang) * rad_lat) + up_n * (sin(ang) * rad_vert))
            rings.append(ring)
        self.tube(rings, v0=0.02, v1=0.38)

    def finish(self):
        bmesh.ops.recalc_face_normals(self.bm, faces=list(self.bm.faces))
        bmesh.ops.triangulate(self.bm, faces=list(self.bm.faces), quad_method="FIXED", ngon_method="EAR_CLIP")
        return self.bm


def _place_foliage_cluster(bm_f, uv_f, center, axis, side, span, rng, distant, idx_box):
    """Attach an airy, multi-plane SpeedTree-style cluster of curved botanical leaf-spray cards."""
    up = Vector((0.0, 0.0, 1.0))
    n_cards = 3 if distant else 6
    nu, nv = (1, 2) if distant else (2, 2)
    for c_i in range(n_cards):
        idx_box[0] += 1
        k = idx_box[0]
        jit = Vector((((k * 37) % 19 - 9) * 0.00017, ((k * 53) % 19 - 9) * 0.00017, ((k * 71) % 19 - 9) * 0.00017))
        az = tau * (c_i / n_cards) + rng.uniform(-0.35, 0.35)
        horiz = (axis * cos(az) + side * sin(az)).normalized()
        cross = Vector((-horiz.y, horiz.x, 0.0))
        # Vary tilt from drooping outer eaves to slightly lifted sunlit top sprays!
        if c_i == 0:
            pitch = rng.uniform(0.32, 0.58)
            orig = center + Vector((0.0, 0.0, span * 0.14)) - horiz * (span * 0.25)
        else:
            pitch = rng.uniform(-0.30, 0.24)
            orig = center + horiz * (span * rng.uniform(-0.18, 0.22)) + Vector((0.0, 0.0, rng.uniform(-0.18, 0.24) * span))
        fwd = (horiz * cos(pitch) + up * sin(pitch)).normalized()
        roll = rng.uniform(-0.55, 0.55)
        card_side = (cross * cos(roll) + up * sin(roll))
        card_side = (card_side - fwd * card_side.dot(fwd)).normalized()
        length = span * rng.uniform(0.88, 1.24)
        width = length * rng.uniform(0.82, 1.08)
        ba.add_curved_frond_card(
            bm_f, uv_f, orig, fwd, card_side, length, width,
            arch=rng.uniform(0.18, 0.34), cup=rng.uniform(0.06, 0.14),
            thickness=0.006, nu=nu, nv=nv, uv_box=(0.01, 0.01, 0.99, 0.99), jitter=jit,
        )


def _build_geometry(shape, rng, distant=False):
    h = float(shape["height_m"])
    spread = float(shape["canopy_scale"])
    heading = rng.uniform(0.0, tau)
    lean = Vector((cos(heading), sin(heading), 0.0)) * tan(radians(shape["lean_deg"]))

    def trunk_pt(t):
        sway = sin(t * pi) * 0.14 * (h / 10.0)
        perp = Vector((-sin(heading), cos(heading), 0.0))
        return Vector((0.0, 0.0, h * t)) + lean * h * (max(t, 0.0) ** 1.65) + perp * sway

    wood = _WoodMesh()
    # Fluted tapering main trunk sunk 24 cm below grade so slopes never expose air gaps!
    trunk_sides = 6 if distant else 10
    trunk_steps = 5 if distant else 8
    t_rings = []
    for i in range(trunk_steps + 1):
        t = -0.025 + (0.685 * i / trunk_steps)
        c = trunk_pt(t)
        base_r = h * (0.044 * (1.0 - max(0.0, t)) ** 0.72 + 0.016)
        flare = 1.0 + 0.42 * max(0.0, 1.0 - max(0.0, t) / 0.18) ** 2.0
        ring = []
        for k in range(trunk_sides):
            ang = tau * k / trunk_sides
            flute = 1.0 + 0.16 * max(0.0, 1.0 - max(0.0, t) / 0.25) * cos(ang * 5.0 + heading)
            ring.append(c + Vector((cos(ang), sin(ang), 0.0)) * (base_r * flare * flute))
        t_rings.append(ring)
    wood.tube(t_rings, v0=0.01, v1=0.95)

    # 6 curved plank buttress roots gripping the soil organically!
    n_roots = 4 if distant else 6
    for i in range(n_roots):
        a = heading + i * tau / n_roots + rng.uniform(-0.22, 0.22)
        ray = Vector((cos(a), sin(a), 0.0))
        plank_dir = Vector((-sin(a), cos(a), 0.0))
        reach = h * rng.uniform(0.095, 0.155)
        top_z = rng.uniform(0.14, 0.22)
        top = trunk_pt(top_z) + ray * (h * 0.022)
        foot = ray * reach + Vector((0.0, 0.0, -0.18))
        wood.buttress_root(top, foot, h * 0.032, h * 0.008, plank_dir, sides=4 if distant else 6, segs=2 if distant else 4)

    # Foliation BMesh (Material #1 MASK)
    bm_f = bmesh.new()
    uv_f = bm_f.loops.layers.uv.new("UVMap")
    idx_box = [0]

    # 7 primary gnarled boughs radiating in Fibonacci spiral + secondary forks + upper crown dome!
    n_boughs = 6 if distant else 8
    for i in range(n_boughs):
        a = heading + i * 2.39996 + rng.uniform(-0.18, 0.18)
        ray = Vector((cos(a), sin(a), 0.0))
        side = Vector((-sin(a), cos(a), 0.0))
        t = 0.44 + i * (0.21 / max(n_boughs - 1, 1))
        branch = trunk_pt(t)
        reach = (0.31 - 0.014 * i + rng.uniform(-0.02, 0.03)) * h * spread
        elbow = branch + ray * (reach * 0.54) + Vector((0.0, 0.0, h * (0.09 + 0.011 * i)))
        tip = branch + ray * reach + Vector((0.0, 0.0, h * (0.21 + 0.018 * i)))
        wood.limb(branch, elbow, h * 0.019, h * 0.012, sides=5 if distant else 7, segs=2 if distant else 3, crook=0.14, rng=rng, v0=0.35, v1=0.95)
        wood.limb(elbow, tip, h * 0.012, h * 0.005, sides=4 if distant else 6, segs=2, crook=0.10, rng=rng, v0=0.45, v1=0.98)

        # Mid-limb leaf spray + 2 forked sub-twigs with layered frond clusters!
        if not distant:
            _place_foliage_cluster(bm_f, uv_f, elbow.lerp(tip, 0.45), ray, side, h * spread * 0.21, rng, distant, idx_box)
        n_sub = 2 if distant else 3
        for j in range(n_sub):
            sign = j - (n_sub - 1) * 0.5
            twig = (ray * (0.78 if abs(sign) > 0.2 else 1.0) + side * (sign * 0.72)).normalized()
            attach = elbow.lerp(tip, 0.48 if abs(sign) > 0.2 else 0.92)
            end = attach + twig * (h * spread * rng.uniform(0.08, 0.13)) + Vector((0.0, 0.0, h * rng.uniform(0.03, 0.08)))
            wood.limb(attach, end, h * 0.006, h * 0.0028, sides=4, segs=1, v0=0.55, v1=0.98)
            across = Vector((-twig.y, twig.x, 0.0))
            _place_foliage_cluster(bm_f, uv_f, end, twig, across, h * spread * rng.uniform(0.18, 0.24), rng, distant, idx_box)

    # Crown apex leader tuft sealing the high umbrella silhouette cleanly!
    apex = trunk_pt(0.66) + Vector((0.0, 0.0, h * 0.21))
    wood.limb(trunk_pt(0.62), apex, h * 0.014, h * 0.005, sides=5, segs=2, crook=0.06, rng=rng, v0=0.45, v1=0.96)
    _place_foliage_cluster(bm_f, uv_f, apex, Vector((cos(heading), sin(heading), 0.0)), Vector((-sin(heading), cos(heading), 0.0)),
                           h * spread * 0.25, rng, distant, idx_box)

    bmesh.ops.recalc_face_normals(bm_f, faces=list(bm_f.faces))
    bmesh.ops.triangulate(bm_f, faces=list(bm_f.faces), quad_method="FIXED", ngon_method="EAR_CLIP")
    return wood.finish(), bm_f


def build(recipe, distant=False):
    shape = recipe["sections"]["shape"]
    seed = int(recipe["seed"])
    tex_size = 512 if distant else 1024

    bm_wood, bm_fol = _build_geometry(shape, Random(seed), distant=distant)

    # Bark palette from recipe
    bark_srgb = (shape["bark_r"], shape["bark_g"], shape["bark_b"])
    bark_arrays = ba.paint_bark_atlas(seed=seed + 11, size=tex_size, bark_srgb=bark_srgb, moss_amount=0.42)
    bark_imgs = ba.build_blender_maps(bark_arrays, rgba_keys=())
    mat_bark = ba.opaque_material(bark_imgs, name=f"{recipe['id']} Bark")

    # Leaf palette from recipe (converted to rich natural linear tones)
    leaf_a = sculpting_bake.color(shape, "leaf")[:3]
    leaf_b = sculpting_bake.color(shape, "leaf_alt")[:3]
    pal = {
        "deep": [leaf_a[0] * 0.58, leaf_a[1] * 0.64, leaf_a[2] * 0.55],
        "mid": [leaf_a[0] * 1.15, leaf_a[1] * 1.18, leaf_a[2] * 0.92],
        "tip": [min(1.0, leaf_b[0] * 1.28), min(1.0, leaf_b[1] * 1.22), leaf_b[2] * 0.95],
        "vein": [min(1.0, leaf_b[0] * 1.45), min(1.0, leaf_b[1] * 1.38), min(1.0, leaf_b[2] * 1.12)],
        "twig": [sculpting_bake.linear(bark_srgb[0]) * 0.72, sculpting_bake.linear(bark_srgb[1]) * 0.70, sculpting_bake.linear(bark_srgb[2]) * 0.65],
    }
    fol_arrays = ba.paint_botanical_atlas("broadleaf_spray", seed=seed + 29, size=tex_size, palette=pal)
    fol_imgs = ba.build_blender_maps(fol_arrays, rgba_keys=("color",))
    mat_fol = ba.mask_material(fol_imgs, name=f"{recipe['id']} Foliage", cutoff=0.45)
    ba.declare_part(mat_bark, "structure")
    ba.declare_part(mat_fol, "foliage")

    # Combine into ONE mesh object with 2 material slots (slot 0: bark OPAQUE, slot 1: foliage MASK)!
    # Combine safely by tagging material_index per face on merged BMesh!
    bm_all = bmesh.new()
    uv_all = bm_all.loops.layers.uv.new("UVMap")
    for mat_idx, src in ((0, bm_wood), (1, bm_fol)):
        uv_src = src.loops.layers.uv.active
        vmap = {v: bm_all.verts.new(v.co) for v in src.verts}
        for f in src.faces:
            nf = bm_all.faces.new(tuple(vmap[v] for v in f.verts))
            nf.material_index = mat_idx
            for nlp, olp in zip(nf.loops, f.loops):
                nlp[uv_all].uv = olp[uv_src].uv
        src.free()

    mesh = bpy.data.meshes.new(f"{recipe['id']}_mesh")
    bm_all.to_mesh(mesh)
    bm_all.free()
    for poly in mesh.polygons:
        poly.use_smooth = True
    mesh.materials.append(mat_bark)
    mesh.materials.append(mat_fol)

    body = bpy.data.objects.new(recipe["id"], mesh)
    root = bpy.data.objects.new("asset_root", None)
    for obj in (root, body):
        bpy.context.collection.objects.link(obj)
    body.parent = root
