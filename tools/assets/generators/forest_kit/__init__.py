"""Ancestral Forest kit: SpeedTree-style botanical flora, sculpted geology and ground cover.

Trees, shrubs, ferns, Araucaria, Cecropia and Tree Ferns use high-detail 1024 px
botanical alpha-cutout (`MASK`) curved 3D frond cards + deeply furrowed mossy bark
(`OPAQUE`). Rocks and fallen logs use high-resolution sculpted meshes baked to
1024 px PBR maps. Grass, flowers, reeds and lilypads use rich multi-blade /
multi-petal closed vertex-colored meshes. Every shell is a strictly closed
outward-wound two-manifold (`ART-003-I01`, `ART-009-I03`, `ART-010`).
"""

from math import cos, radians, sin, tau
from random import Random

import bmesh
import bpy
import numpy as np
from mathutils import Vector

from generators.sculpt import bake, sdf, surface

from . import botanical_atlas as ba
from . import materials, shapes

# Runtime triangle & texture targets per sculpted geology/log kind (within 4x ART-010 budgets).
SCULPTED = {
    "tree": (shapes.tree, materials.tree, 0.05, 2200, 1024),
    "rock": (shapes.rock, materials.rock, 0.013, 1600, 1024),
    "log": (shapes.log, materials.log, 0.012, 1400, 1024),
    "shrub": (shapes.shrub, materials.shrub, 0.02, 340, 512),
}


def _smart_uv(obj):
    bpy.ops.object.select_all(action="DESELECT")
    obj.select_set(True)
    bpy.context.view_layer.objects.active = obj
    bpy.ops.object.mode_set(mode="EDIT")
    bpy.ops.mesh.select_all(action="SELECT")
    bpy.ops.uv.smart_project(angle_limit=radians(60), island_margin=0.0, area_weight=0.0,
                             correct_aspect=True, scale_to_bounds=False)
    bpy.ops.uv.pack_islands(margin=0.01, rotate=True, shape_method="CONCAVE", scale=True)
    bpy.ops.object.mode_set(mode="OBJECT")


def _triangulate(obj):
    data = bmesh.new()
    data.from_mesh(obj.data)
    bmesh.ops.triangulate(data, faces=list(data.faces), quad_method="FIXED", ngon_method="EAR_CLIP")
    bmesh.ops.recalc_face_normals(data, faces=list(data.faces))
    data.to_mesh(obj.data)
    data.free()
    for polygon in obj.data.polygons:
        polygon.use_smooth = True


def _leaf_mask(sculpt, prims):
    leaves = [prim for prim in prims if prim.tags.get("leaves")]
    bark = [prim for prim in prims if prim.tags.get("bark")]
    if not leaves or not bark:
        return
    points = np.array([tuple(vertex.co) for vertex in sculpt.data.vertices])
    near_leaf = np.min([sdf.distance(prim, points) for prim in leaves], axis=0)
    near_bark = np.min([sdf.distance(prim, points) for prim in bark], axis=0)
    mask = np.clip(0.5 + (near_bark - near_leaf) / 0.3, 0.0, 1.0)
    attribute = sculpt.data.attributes.new("leaf_mask", "FLOAT", "POINT")
    attribute.data.foreach_set("value", mask.astype(np.float32))


def _check_closed(obj, kind):
    data = bmesh.new()
    data.from_mesh(obj.data)
    open_edges = sum(1 for edge in data.edges if not edge.is_manifold)
    data.free()
    if open_edges:
        raise ValueError(f"the {kind} runtime mesh has {open_edges} non-manifold edges; thicken thin parts")


def build_sculpted(kind, recipe):
    shape, material, voxel, triangles, size = SCULPTED[kind]
    params = recipe["sections"]["shape"]
    prims, landmarks = shape(params, recipe["seed"])
    root = bpy.data.objects.new("asset_root", None)
    bpy.context.collection.objects.link(root)
    sculpt = surface.link("sculpt", surface.field_mesh(f"{kind} sculpt", prims, voxel))
    for polygon in sculpt.data.polygons:
        polygon.use_smooth = True
    _leaf_mask(sculpt, prims)
    sculpt.data.materials.append(material(params, landmarks))
    body = surface.link(kind, surface.field_mesh(f"{kind} runtime", prims, voxel * 1.25))
    surface.decimate(body, triangles)
    _triangulate(body)
    _check_closed(body, kind)
    _smart_uv(body)
    cage = bake.uniform_cage(body, 0.25 * voxel * 4)
    images = bake.images(size)
    body.data.materials.append(bake.runtime_material(images))
    bake.bake_maps(body, [sculpt], cage, images, ao_distance=0.6 * (prims[0].r1 if prims[0].kind == "cone" else 0.5))
    for obj in (sculpt, cage):
        bpy.data.objects.remove(obj)
    body.parent = root


def _jit(idx_box):
    idx_box[0] += 1
    k = idx_box[0]
    return Vector((((k * 37) % 19 - 9) * 0.00017, ((k * 53) % 19 - 9) * 0.00017, ((k * 71) % 19 - 9) * 0.00017))


def _add_woody_stem(bm, uv_l, p0, p1, r0, r1, uv_box, jitter, sides=5, segs=3, crook=0.06, rng=None):
    a, b = Vector(p0), Vector(p1)
    vec = b - a
    if vec.length < 1e-4:
        return
    ax = vec.normalized()
    ref = Vector((0, 0, 1)) if abs(ax.z) < 0.9 else Vector((1, 0, 0))
    u = ref.cross(ax).normalized()
    v = ax.cross(u).normalized()
    u0, v0, u1, v1 = uv_box
    cd = (u * rng.uniform(-1, 1) + v * rng.uniform(-1, 1)).normalized() if rng else u
    rings = []
    for s in range(segs + 1):
        t = s / segs
        rad = r0 + (r1 - r0) * t
        c = a.lerp(b, t) + cd * (sin(t * 3.14159265) * crook)
        ring = [bm.verts.new(c + (u * cos(tau * k / sides) + v * sin(tau * k / sides)) * rad + jitter)
                for k in range(sides)]
        rings.append(ring)
    for i in range(segs):
        ta = v0 + (v1 - v0) * (i / segs)
        tb = v0 + (v1 - v0) * ((i + 1) / segs)
        for k in range(sides):
            kn = (k + 1) % sides
            ua = u0 + (u1 - u0) * (k / sides)
            ub = u0 + (u1 - u0) * ((k + 1) / sides)
            fc = bm.faces.new((rings[i][k], rings[i][kn], rings[i + 1][kn], rings[i + 1][k]))
            for lp, uv in zip(fc.loops, ((ua, ta), (ub, ta), (ub, tb), (ua, tb))):
                lp[uv_l].uv = uv
    for cap, tv in ((list(reversed(rings[0])), v0), (list(rings[-1]), v1)):
        fc = bm.faces.new(cap)
        for lp in fc.loops:
            lp[uv_l].uv = ((u0 + u1) * 0.5, tv)


def build_botanical_shrub(recipe):
    """Lush rainforest Philodendron/understory shrub (1 MASK material, 0 green play-dough blobs!)."""
    params = recipe["sections"]["shape"]
    size = float(params["size_m"])
    seed = int(recipe["seed"])
    rng = Random(seed)

    bm = bmesh.new()
    uv_l = bm.loops.layers.uv.new("UVMap")
    idx_box = [0]
    up = Vector((0.0, 0.0, 1.0))

    # 6 crooked woody radiating bush stems mapped into the opaque bark strip (v in [0.02..0.12])
    stem_tips = []
    for i in range(6):
        ang = tau * (i / 6.0) + rng.uniform(-0.26, 0.26)
        ray = Vector((cos(ang), sin(ang), 0.0))
        reach = size * rng.uniform(0.24, 0.42)
        top_z = size * rng.uniform(0.28, 0.48)
        p0 = ray * (size * 0.04) + Vector((0.0, 0.0, -0.06))
        p1 = ray * reach + Vector((0.0, 0.0, top_z))
        _add_woody_stem(bm, uv_l, p0, p1, 0.032 * size, 0.012 * size,
                        (0.04, 0.02, 0.96, 0.12), _jit(idx_box), sides=5, segs=3, crook=0.05 * size, rng=rng)
        stem_tips.append((p1, ray))

    # 22 layered arching botanical broadleaf spray cards in 3 tiers (ground skirt, mid dome, sunlit shoots!)
    # Low outer ground-hugging skirt (9 cards)
    for i in range(9):
        ang = tau * (i / 9.0) + rng.uniform(-0.22, 0.22)
        ray = Vector((cos(ang), sin(ang), 0.0))
        side = Vector((-ray.y, ray.x, 0.0))
        orig = ray * (size * rng.uniform(0.06, 0.18)) + Vector((0.0, 0.0, size * rng.uniform(0.06, 0.16)))
        fwd = (ray * 0.92 + up * rng.uniform(0.18, 0.42)).normalized()
        ln = size * rng.uniform(0.56, 0.78)
        ba.add_curved_frond_card(
            bm, uv_l, orig, fwd, side, ln, ln * rng.uniform(0.84, 1.06),
            arch=rng.uniform(0.26, 0.40), cup=0.10, thickness=0.004, nu=2, nv=2,
            uv_box=(0.01, 0.16, 0.99, 0.99), jitter=_jit(idx_box),
        )
    # Mid radiating leafy crown (8 cards)
    for i in range(8):
        ang = tau * (i / 8.0) + 0.38 + rng.uniform(-0.22, 0.22)
        ray = Vector((cos(ang), sin(ang), 0.0))
        side = Vector((-ray.y, ray.x, 0.0))
        orig = ray * (size * rng.uniform(0.04, 0.16)) + Vector((0.0, 0.0, size * rng.uniform(0.22, 0.36)))
        fwd = (ray * 0.78 + up * rng.uniform(0.45, 0.72)).normalized()
        ln = size * rng.uniform(0.52, 0.72)
        ba.add_curved_frond_card(
            bm, uv_l, orig, fwd, side, ln, ln * rng.uniform(0.86, 1.08),
            arch=rng.uniform(0.22, 0.36), cup=0.11, thickness=0.004, nu=2, nv=2,
            uv_box=(0.01, 0.16, 0.99, 0.99), jitter=_jit(idx_box),
        )
    # Upper sunlit shoots sealing the crown organically (5 cards)
    for i in range(5):
        ang = tau * (i / 5.0) + 0.18 + rng.uniform(-0.24, 0.24)
        ray = Vector((cos(ang), sin(ang), 0.0))
        side = Vector((-ray.y, ray.x, 0.0))
        orig = ray * (size * 0.04) + Vector((0.0, 0.0, size * rng.uniform(0.32, 0.44)))
        fwd = (ray * 0.46 + up * 0.89).normalized()
        ln = size * rng.uniform(0.42, 0.56)
        ba.add_curved_frond_card(
            bm, uv_l, orig, fwd, side, ln, ln * 0.94,
            arch=rng.uniform(0.18, 0.30), cup=0.12, thickness=0.004, nu=2, nv=2,
            uv_box=(0.01, 0.16, 0.99, 0.99), jitter=_jit(idx_box),
        )

    bmesh.ops.recalc_face_normals(bm, faces=list(bm.faces))
    bmesh.ops.triangulate(bm, faces=list(bm.faces), quad_method="FIXED", ngon_method="EAR_CLIP")
    mesh = bpy.data.meshes.new("Forest shrub")
    bm.to_mesh(mesh)
    bm.free()
    for p in mesh.polygons:
        p.use_smooth = True

    la = bake.color(params, "leaf")[:3]
    lb = bake.color(params, "leaf_alt")[:3]
    pal = {
        "deep": [la[0] * 0.58, la[1] * 0.65, la[2] * 0.55],
        "mid": [la[0] * 1.15, la[1] * 1.18, la[2] * 0.90],
        "tip": [min(1.0, lb[0] * 1.25), min(1.0, lb[1] * 1.22), lb[2] * 0.92],
        "vein": [min(1.0, lb[0] * 1.48), min(1.0, lb[1] * 1.42), min(1.0, lb[2] * 1.10)],
        "twig": [0.095, 0.068, 0.038],
    }
    imgs = ba.build_blender_maps(ba.paint_botanical_atlas("tropical_shrub", seed=seed + 17, size=1024, palette=pal), rgba_keys=("color",))
    mesh.materials.append(ba.mask_material(imgs, "Tropical Understory Shrub", cutoff=0.45))

    root = bpy.data.objects.new("asset_root", None)
    body = bpy.data.objects.new("shrub", mesh)
    for obj in (root, body):
        bpy.context.collection.objects.link(obj)
    body.parent = root
    _check_closed(body, "shrub")


def build_botanical_fern(recipe):
    """Feathery prehistoric sword-fern rosette (1 MASK material, 14 arching pinnate fronds!)."""
    params = recipe["sections"]["shape"]
    size = float(params["size_m"])
    seed = int(recipe["seed"])
    rng = Random(seed)

    bm = bmesh.new()
    uv_l = bm.loops.layers.uv.new("UVMap")
    idx_box = [0]
    up = Vector((0.0, 0.0, 1.0))

    # Outer drooping tier (9 long arching pinnate fronds) + inner rising tier (5 fresh young fronds)!
    tiers = ((9, 0.78, 1.04, 0.42, 0.44), (5, 0.48, 0.68, 0.78, 0.30))
    for count, l_min, l_max, pitch_base, arch_val in tiers:
        for i in range(count):
            ang = tau * (i / count) + (0.34 if count == 5 else 0.0) + rng.uniform(-0.18, 0.18)
            ray = Vector((cos(ang), sin(ang), 0.0))
            side = Vector((-ray.y, ray.x, 0.0))
            pitch = pitch_base + rng.uniform(-0.08, 0.10)
            fwd = (ray * cos(pitch) + up * sin(pitch)).normalized()
            length = size * rng.uniform(l_min, l_max)
            width = length * rng.uniform(0.38, 0.46)
            orig = ray * (size * 0.03) + Vector((0.0, 0.0, 0.02))
            ba.add_curved_frond_card(
                bm, uv_l, orig, fwd, side, length, width,
                arch=arch_val + rng.uniform(-0.05, 0.05), cup=0.08,
                thickness=0.0035, nu=2, nv=4, uv_box=(0.01, 0.01, 0.99, 0.99), jitter=_jit(idx_box),
            )

    bmesh.ops.recalc_face_normals(bm, faces=list(bm.faces))
    bmesh.ops.triangulate(bm, faces=list(bm.faces), quad_method="FIXED", ngon_method="EAR_CLIP")
    mesh = bpy.data.meshes.new("Forest fern")
    bm.to_mesh(mesh)
    bm.free()
    for p in mesh.polygons:
        p.use_smooth = True

    b_col = bake.color(params, "base")[:3]
    t_col = bake.color(params, "tip")[:3]
    pal = {
        "deep": [b_col[0] * 0.85, b_col[1] * 0.85, b_col[2] * 0.80],
        "mid": [b_col[0] * 0.45 + t_col[0] * 0.55, b_col[1] * 0.45 + t_col[1] * 0.55, b_col[2] * 0.45 + t_col[2] * 0.55],
        "tip": [min(1.0, t_col[0] * 1.18), min(1.0, t_col[1] * 1.15), t_col[2] * 0.92],
        "vein": [min(1.0, t_col[0] * 1.35), min(1.0, t_col[1] * 1.30), min(1.0, t_col[2] * 1.10)],
        "twig": [0.115, 0.095, 0.045],
    }
    imgs = ba.build_blender_maps(ba.paint_botanical_atlas("fern_frond", seed=seed + 23, size=1024, palette=pal), rgba_keys=("color",))
    mesh.materials.append(ba.mask_material(imgs, "Prehistoric Sword Fern", cutoff=0.45))

    root = bpy.data.objects.new("asset_root", None)
    body = bpy.data.objects.new("fern", mesh)
    for obj in (root, body):
        bpy.context.collection.objects.link(obj)
    body.parent = root
    _check_closed(body, "fern")


def _append_blades(vertices, faces, colors, blades, base_color, tip_color, dry_every=0):
    dry_base = (0.14, 0.11, 0.04, 1.0)
    dry_tip = (0.28, 0.23, 0.07, 1.0)
    for b_idx, (rings, tip) in enumerate(blades):
        is_dry = dry_every > 0 and (b_idx % dry_every == 3)
        bc = dry_base if is_dry else base_color
        tc = dry_tip if is_dry else tip_color
        shade = 0.88 + 0.24 * ((b_idx * 37) % 11) / 10.0
        start = len(vertices)
        sides = len(rings[0])
        for row, ring in enumerate(rings):
            fraction = row / len(rings)
            col = tuple(min(1.0, (a + (b - a) * fraction) * shade) if ch < 3 else 1.0
                        for ch, (a, b) in enumerate(zip(bc, tc)))
            vertices.extend(tuple(point) for point in ring)
            colors.extend([col] * sides)
        vertices.append(tuple(tip))
        colors.append(tuple(min(1.0, tc[ch] * shade) if ch < 3 else 1.0 for ch in range(4)))
        faces.append(tuple(start + index for index in reversed(range(sides))))
        for row in range(len(rings) - 1):
            for index in range(sides):
                following = (index + 1) % sides
                faces.append((start + row * sides + index, start + row * sides + following,
                              start + (row + 1) * sides + following, start + (row + 1) * sides + index))
        last = start + (len(rings) - 1) * sides
        for index in range(sides):
            faces.append((last + index, last + (index + 1) % sides, len(vertices) - 1))


def _append_blossom(vertices, faces, colors, center, radius, yaw, col_petal, col_center):
    """Closed 5-petal cupped wildflower blossom + golden stamen dome (ZERO crude octahedrons!)."""
    cx, cy, cz = center
    # Central stamen dome (closed 5-sided bipyramid)
    st = len(vertices)
    cr = radius * 0.30
    vertices.append((cx, cy, cz + cr * 0.72))
    colors.append(col_center)
    vertices.append((cx, cy, cz - cr * 0.45))
    colors.append(col_center)
    for k in range(5):
        a = yaw + tau * k / 5.0
        vertices.append((cx + cos(a) * cr, cy + sin(a) * cr, cz + cr * 0.12))
        colors.append(col_center)
    for k in range(5):
        kn = (k + 1) % 5
        faces.append((st, st + 2 + k, st + 2 + kn))
        faces.append((st + 1, st + 2 + kn, st + 2 + k))

    # 5 radiating cupped petals (closed diamond pillows slightly lifted at tip!)
    for k in range(5):
        a = yaw + tau * k / 5.0
        ca, sa = cos(a), sin(a)
        px, py = -sa, ca
        p_st = len(vertices)
        r_in = radius * 0.22
        r_mid = radius * 0.66
        r_out = radius * 1.12
        hw = radius * 0.34
        pts = [
            (cx + ca * r_in, cy + sa * r_in, cz + 0.002),
            (cx + ca * r_mid + px * hw, cy + sa * r_mid + py * hw, cz + radius * 0.14),
            (cx + ca * r_out, cy + sa * r_out, cz + radius * 0.24),
            (cx + ca * r_mid - px * hw, cy + sa * r_mid - py * hw, cz + radius * 0.14),
            (cx + ca * r_mid, cy + sa * r_mid, cz + radius * 0.22),  # upper crest
            (cx + ca * r_mid, cy + sa * r_mid, cz + radius * 0.05),  # lower keel
        ]
        vertices.extend(pts)
        colors.extend([col_center, col_petal, col_petal, col_petal, col_petal, col_petal])
        for i in range(4):
            j = (i + 1) % 4
            faces.append((p_st + 4, p_st + i, p_st + j))
            faces.append((p_st + 5, p_st + j, p_st + i))


def _append_capsule(vertices, faces, colors, top, direction, radius, length, col):
    axis = Vector(direction).normalized()
    side = axis.orthogonal().normalized()
    other = axis.cross(side).normalized()
    top_v = Vector(top)
    bot_v = top_v - axis * length
    sides = 6
    rings = [
        (bot_v - axis * radius * 0.4, radius * 0.45),
        (bot_v + axis * length * 0.15, radius),
        (top_v - axis * length * 0.15, radius),
        (top_v + axis * radius * 0.35, radius * 0.45),
    ]
    start = len(vertices)
    for center, rad in rings:
        for k in range(sides):
            ang = tau * k / sides
            p = center + side * cos(ang) * rad + other * sin(ang) * rad
            vertices.append(tuple(p))
            colors.append(col)
    faces.append(tuple(start + k for k in reversed(range(sides))))
    for row in range(len(rings) - 1):
        for k in range(sides):
            nk = (k + 1) % sides
            faces.append((start + row * sides + k, start + row * sides + nk,
                          start + (row + 1) * sides + nk, start + (row + 1) * sides + k))
    last = start + (len(rings) - 1) * sides
    faces.append(tuple(last + k for k in range(sides)))


def _append_lilypad(vertices, faces, colors, ox, oy, radius, rot, inner_col, outer_col):
    steps = 14
    notch = 0.46
    half_h = 0.008
    start = len(vertices)
    vertices.append((ox, oy, half_h * 0.65))
    colors.append(inner_col)
    vertices.append((ox, oy, -half_h))
    colors.append(inner_col)
    rim_top, rim_bot = [], []
    for i in range(steps):
        frac = i / (steps - 1)
        ang = rot + notch * 0.5 + (tau - notch) * frac
        r = radius * (0.94 + 0.06 * sin(frac * tau * 2.0))
        x, y = ox + cos(ang) * r, oy + sin(ang) * r
        rim_top.append(len(vertices))
        vertices.append((x, y, half_h * 1.45))  # Slight raised curled tropical lilypad rim!
        colors.append(outer_col)
        rim_bot.append(len(vertices))
        vertices.append((x, y, -half_h))
        colors.append(inner_col)
    for i in range(steps - 1):
        faces.append((start, rim_top[i], rim_top[i + 1]))
        faces.append((start + 1, rim_bot[i + 1], rim_bot[i]))
        faces.append((rim_top[i], rim_bot[i], rim_bot[i + 1], rim_top[i + 1]))
    faces.append((start, start + 1, rim_bot[0], rim_top[0]))
    faces.append((start, rim_top[-1], rim_bot[-1], start + 1))


def _vertex_colored_mesh(vertices, faces, colors):
    mesh = bpy.data.meshes.new("foliage")
    mesh.from_pydata(vertices, [], faces)
    attribute = mesh.color_attributes.new("Col", "FLOAT_COLOR", "POINT")
    for index, col in enumerate(colors):
        attribute.data[index].color = col
    return mesh


def build_blades(kind, recipe):
    params = recipe["sections"]["shape"]
    vertices, faces, colors = [], [], []
    roughness = 0.72
    if kind == "grass":
        blades = shapes.grass(params, recipe["seed"])
        _append_blades(vertices, faces, colors, blades, bake.color(params, "base"), bake.color(params, "tip"), dry_every=5)
    elif kind == "flower":
        blades, blossoms = shapes.flower(params, recipe["seed"])
        _append_blades(vertices, faces, colors, blades, bake.color(params, "base"), bake.color(params, "tip"))
        white = bake.color(params, "petal_a")
        gold = bake.color(params, "petal_b")
        stamen = (0.85, 0.58, 0.08, 1.0)
        for center, rad, is_a, yaw in blossoms:
            _append_blossom(vertices, faces, colors, center, rad, yaw, white if is_a else gold, stamen)
        roughness = 0.66
    elif kind == "reed":
        blades, cattails = shapes.reed(params, recipe["seed"])
        _append_blades(vertices, faces, colors, blades, bake.color(params, "base"), bake.color(params, "tip"), dry_every=6)
        head_col = bake.color(params, "head")
        for top, direction, rad, length in cattails:
            _append_capsule(vertices, faces, colors, top, direction, rad, length, head_col)
        roughness = 0.76
    elif kind == "lilypad":
        pads = shapes.lilypad(params, recipe["seed"])
        inner = bake.color(params, "inner")
        outer = bake.color(params, "outer")
        for idx, (ox, oy, rad, rot) in enumerate(pads):
            _append_lilypad(vertices, faces, colors, ox, oy, rad, rot, inner, outer)
            if idx == 0:
                # Delicate cream-rose Amazonian water-lily bloom perched on main pad!
                _append_blossom(vertices, faces, colors, (ox + rad * 0.15, oy - rad * 0.12, 0.022),
                                rad * 0.34, rot, (0.94, 0.85, 0.86, 1.0), (0.92, 0.68, 0.14, 1.0))
        roughness = 0.40
    root = bpy.data.objects.new("asset_root", None)
    bpy.context.collection.objects.link(root)
    body = surface.link(kind, _vertex_colored_mesh(vertices, faces, colors))
    _triangulate(body)
    _check_closed(body, kind)
    _smart_uv(body)
    material = bpy.data.materials.new(f"Forest kit {kind}")
    material.use_nodes = True
    material.use_backface_culling = True
    n = bake.Nodes(material)
    attribute = n.new("ShaderNodeVertexColor")
    attribute.layer_name = "Col"
    shader = n.nodes["Principled BSDF"]
    n.link(attribute.outputs["Color"], shader.inputs["Base Color"])
    shader.inputs["Roughness"].default_value = roughness
    shader.inputs["Metallic"].default_value = 0.0
    body.data.materials.append(material)
    body.parent = root


def builder(kind):
    if kind == "tree":
        from . import broadleaf
        return broadleaf.build
    if kind == "shrub":
        return build_botanical_shrub
    if kind == "fern":
        return build_botanical_fern
    if kind in SCULPTED:
        return lambda recipe: build_sculpted(kind, recipe)
    return lambda recipe: build_blades(kind, recipe)
