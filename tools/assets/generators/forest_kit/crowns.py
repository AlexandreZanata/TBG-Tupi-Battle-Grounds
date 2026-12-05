"""Prehistoric South American botanical landmarks: Parana pine, Cecropia and Tree Fern (ENV04-ENV05).

Each uses 2 single-sided glTF materials (`OPAQUE` 1024 px species bark + `MASK` 1024 px
botanical alpha-cutout curved 3D frond cards) within ART-010 budgets.
"""

from math import cos, pi, sin, tau
from random import Random

import bmesh
import bpy
from mathutils import Vector

from . import botanical_atlas as ba
from .broadleaf import _WoodMesh


def _merge_two_mats(bm_wood, bm_fol, mat_bark, mat_fol, asset_id):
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

    mesh = bpy.data.meshes.new(f"{asset_id}_mesh")
    bm_all.to_mesh(mesh)
    bm_all.free()
    for poly in mesh.polygons:
        poly.use_smooth = True
    ba.declare_part(mat_bark, "structure")
    ba.declare_part(mat_fol, "foliage")
    mesh.materials.append(mat_bark)
    mesh.materials.append(mat_fol)

    body = bpy.data.objects.new(asset_id, mesh)
    root = bpy.data.objects.new("asset_root", None)
    for obj in (root, body):
        bpy.context.collection.objects.link(obj)
    body.parent = root


def _jit(idx_box):
    idx_box[0] += 1
    k = idx_box[0]
    return Vector((((k * 37) % 19 - 9) * 0.00017, ((k * 53) % 19 - 9) * 0.00017, ((k * 71) % 19 - 9) * 0.00017))


def build_parana_pine(recipe):
    """Authentic Brazilian Parana Pine (Araucaria angustifolia) with candelabra needle tufts."""
    seed = int(recipe["seed"])
    rng = Random(seed)
    wood = _WoodMesh()
    bm_f = bmesh.new()
    uv_f = bm_f.loops.layers.uv.new("UVMap")
    idx_box = [0]
    up = Vector((0.0, 0.0, 1.0))

    # Tall stately reddish-brown Araucaria column with flared root collar (9.4 m tall)
    t_rings = []
    for i in range(9):
        t = i / 8.0
        z = -0.24 + 9.65 * t
        c = Vector((0.18 * (t ** 1.4), -0.12 * (t ** 1.4), z))
        rad = (0.37 * (1.0 - t * 0.72)) * (1.0 + 0.32 * max(0.0, 1.0 - t / 0.14) ** 2.0)
        ring = []
        for k in range(10):
            a = tau * k / 10
            flute = 1.0 + 0.10 * max(0.0, 1.0 - t / 0.16) * cos(a * 5.0)
            ring.append(c + Vector((cos(a), sin(a), 0.0)) * (rad * flute))
        t_rings.append(ring)
    wood.tube(t_rings, v0=0.01, v1=0.98)

    # 4 candelabra branch whorls with sweeping downward-then-upturned arms + spiky needle rosettes!
    whorls = (
        (5.4, 2.85, 5, 1.38),
        (6.9, 2.65, 7, 1.28),
        (8.1, 1.95, 6, 1.15),
        (9.0, 1.15, 5, 0.96),
    )
    for level, (z_lvl, span, limbs, card_sz) in enumerate(whorls):
        for j in range(limbs):
            a = tau * (j / limbs + level * 0.21) + rng.uniform(-0.12, 0.12)
            ray = Vector((cos(a), sin(a), 0.0))
            side = Vector((-sin(a), cos(a), 0.0))
            base = Vector((0.10, -0.07, z_lvl + rng.uniform(-0.16, 0.16)))
            reach = span * rng.uniform(0.84, 1.12)
            elbow = base + ray * (reach * 0.68) - Vector((0.0, 0.0, 0.34))
            tip = elbow + ray * (reach * 0.36) + Vector((0.0, 0.0, 0.88))
            wood.limb(base, elbow, 0.11, 0.06, sides=6, segs=2, crook=0.07, rng=rng, v0=0.35, v1=0.95)
            wood.limb(elbow, tip, 0.06, 0.032, sides=5, segs=2, v0=0.50, v1=0.98)

            # Attach 3 crossed upturned candelabra needle-rosette cards at each limb tip + mid-bend!
            for anchor, sc in ((elbow.lerp(tip, 0.55), 0.82), (tip, 1.05)):
                for rot_idx in range(2):
                    az = a + (rot_idx - 0.5) * 1.15 + rng.uniform(-0.22, 0.22)
                    h_dir = Vector((cos(az), sin(az), 0.0))
                    c_side = Vector((-h_dir.y, h_dir.x, 0.0))
                    fwd = (h_dir * 0.94 + up * rng.uniform(0.18, 0.42)).normalized()
                    orig = anchor - h_dir * (card_sz * sc * 0.32) + Vector((0.0, 0.0, -0.08 + rot_idx * 0.14))
                    ba.add_curved_frond_card(
                        bm_f, uv_f, orig, fwd, c_side, card_sz * sc, card_sz * sc * 0.96,
                        arch=-0.16, cup=0.14, thickness=0.006, nu=2, nv=2, jitter=_jit(idx_box),
                    )
    # Crown center needle cap!
    for k in range(3):
        az = tau * k / 3.0
        h_dir = Vector((cos(az), sin(az), 0.0))
        c_side = Vector((-h_dir.y, h_dir.x, 0.0))
        ba.add_curved_frond_card(
            bm_f, uv_f, Vector((0.18, -0.12, 9.25)) - h_dir * 0.45,
            (h_dir * 0.95 + up * 0.22).normalized(), c_side, 1.35, 1.30,
            arch=-0.12, cup=0.16, thickness=0.006, nu=2, nv=2, jitter=_jit(idx_box),
        )

    bmesh.ops.recalc_face_normals(bm_f, faces=list(bm_f.faces))
    bmesh.ops.triangulate(bm_f, faces=list(bm_f.faces), quad_method="FIXED", ngon_method="EAR_CLIP")

    bark_imgs = ba.build_blender_maps(
        ba.paint_bark_atlas(seed=seed + 5, size=1024, bark_srgb=(0.35, 0.23, 0.16), moss_amount=0.30),
        rgba_keys=(),
    )
    pal = {
        "deep": [0.022, 0.072, 0.036],
        "mid": [0.048, 0.145, 0.068],
        "tip": [0.095, 0.225, 0.095],
        "vein": [0.135, 0.260, 0.120],
        "twig": [0.110, 0.068, 0.042],
    }
    fol_imgs = ba.build_blender_maps(
        ba.paint_botanical_atlas("araucaria_bough", seed=seed + 19, size=1024, palette=pal),
        rgba_keys=("color",),
    )
    _merge_two_mats(
        wood.finish(), bm_f,
        ba.opaque_material(bark_imgs, "Parana Pine Bark"),
        ba.mask_material(fol_imgs, "Parana Pine Needles", cutoff=0.45),
        recipe["id"],
    )


def build_cecropia(recipe):
    """Authentic South American Cecropia (Embauba) pioneer tree with stilt roots & palmate fans."""
    seed = int(recipe["seed"])
    rng = Random(seed)
    wood = _WoodMesh()
    bm_f = bmesh.new()
    uv_f = bm_f.loops.layers.uv.new("UVMap")
    idx_box = [0]
    up = Vector((0.0, 0.0, 1.0))

    # Slender pale-grayish ringed trunk with curved tropical prop/stilt roots!
    joints = [Vector((0.0, 0.0, -0.22)), Vector((0.08, 0.12, 2.7)), Vector((0.34, 0.06, 4.7))]
    wood.limb(joints[0], joints[1], 0.24, 0.19, sides=9, segs=4, crook=0.10, rng=rng, v0=0.01, v1=0.60)
    wood.limb(joints[1], joints[2], 0.19, 0.13, sides=8, segs=3, crook=0.12, rng=rng, v0=0.55, v1=0.96)
    for k in range(6):
        a = k * tau / 6.0 + rng.uniform(-0.24, 0.24)
        ray = Vector((cos(a), sin(a), 0.0))
        plank = Vector((-sin(a), cos(a), 0.0))
        wood.buttress_root(Vector((0.04, 0.06, 0.85)) + ray * 0.12, ray * rng.uniform(0.75, 1.05) + Vector((0, 0, -0.16)),
                           0.085, 0.032, plank, sides=5, segs=3)

    # 7 candelabra limbs tipped with clusters of iconic 9-lobed palmate umbrella leaves!
    for limb in range(7):
        a = tau * limb / 7.0 + rng.uniform(-0.18, 0.18)
        radial = Vector((cos(a), sin(a), 0.0))
        reach = 0.85 + (limb % 3) * 0.52 + rng.uniform(0.05, 0.45)
        start = joints[1] if limb % 3 == 0 else joints[2]
        elbow = start + radial * (reach * 0.65) + Vector((0.0, 0.0, 0.72 + (limb % 2) * 0.26))
        end = elbow + radial * (reach * 0.56) + Vector((0.0, 0.0, 0.78 + (2 - limb % 3) * 0.42))
        wood.limb(start, elbow, 0.12, 0.075, sides=6, segs=2, crook=0.10, rng=rng, v0=0.40, v1=0.90)
        wood.limb(elbow, end, 0.075, 0.035, sides=5, segs=2, crook=0.14, rng=rng, v0=0.55, v1=0.98)

        for n in range(7):
            b = tau * n / 7.0 + rng.uniform(-0.22, 0.22)
            ray = Vector((cos(b), sin(b), 0.0))
            side = Vector((-ray.y, ray.x, 0.0))
            petiole_tip = end + ray * rng.uniform(0.28, 0.55) + Vector((0.0, 0.0, rng.uniform(0.06, 0.48)))
            wood.limb(end, petiole_tip, 0.018, 0.010, sides=4, segs=1, v0=0.70, v1=0.98)
            fwd = (ray * 0.92 + up * rng.uniform(-0.28, 0.22)).normalized()
            sz = rng.uniform(0.95, 1.38)
            ba.add_curved_frond_card(
                bm_f, uv_f, petiole_tip - fwd * (sz * 0.22), fwd, side, sz, sz * 1.02,
                arch=rng.uniform(0.22, 0.36), cup=0.10, thickness=0.005, nu=2, nv=2, jitter=_jit(idx_box),
            )

    bmesh.ops.recalc_face_normals(bm_f, faces=list(bm_f.faces))
    bmesh.ops.triangulate(bm_f, faces=list(bm_f.faces), quad_method="FIXED", ngon_method="EAR_CLIP")

    bark_imgs = ba.build_blender_maps(
        ba.paint_bark_atlas(seed=seed + 7, size=1024, bark_srgb=(0.45, 0.42, 0.37), moss_amount=0.35),
        rgba_keys=(),
    )
    pal = {
        "deep": [0.055, 0.135, 0.040],
        "mid": [0.115, 0.235, 0.065],
        "tip": [0.205, 0.335, 0.098],
        "vein": [0.340, 0.430, 0.230],  # Silvery-sage Cecropia ribs!
        "twig": [0.180, 0.165, 0.135],
    }
    fol_imgs = ba.build_blender_maps(
        ba.paint_botanical_atlas("cecropia_fan", seed=seed + 23, size=1024, palette=pal),
        rgba_keys=("color",),
    )
    _merge_two_mats(
        wood.finish(), bm_f,
        ba.opaque_material(bark_imgs, "Cecropia Bark"),
        ba.mask_material(fol_imgs, "Cecropia Palmate Leaves", cutoff=0.45),
        recipe["id"],
    )


def build_tree_fern(recipe):
    """Prehistoric giant Cyathea Tree Fern with scaly fibrous trunk & 14 arching pinnate fronds."""
    seed = int(recipe["seed"])
    rng = Random(seed)
    wood = _WoodMesh()
    bm_f = bmesh.new()
    uv_f = bm_f.loops.layers.uv.new("UVMap")
    idx_box = [0]
    up = Vector((0.0, 0.0, 1.0))

    crown = Vector((0.06, -0.04, 1.24))
    wood.limb((0.0, 0.0, -0.18), crown, 0.165, 0.095, sides=10, segs=5, crook=0.05, rng=rng, v0=0.01, v1=0.96)

    # Two tiers of gracefully arching feathery pinnate fronds (outer drooping + inner rising)!
    tiers = ((9, 1.35, 1.72, 0.28, 0.42), (5, 0.90, 1.18, 0.62, 0.28))
    for count, l_min, l_max, pitch_base, arch_val in tiers:
        for i in range(count):
            a = tau * (i / count) + rng.uniform(-0.18, 0.18) + (0.35 if count == 5 else 0.0)
            ray = Vector((cos(a), sin(a), 0.0))
            side = Vector((-ray.y, ray.x, 0.0))
            pitch = pitch_base + rng.uniform(-0.08, 0.10)
            fwd = (ray * cos(pitch) + up * sin(pitch)).normalized()
            length = rng.uniform(l_min, l_max)
            width = length * rng.uniform(0.38, 0.46)
            orig = crown + ray * 0.04 + Vector((0.0, 0.0, -0.06 if count == 9 else 0.05))
            ba.add_curved_frond_card(
                bm_f, uv_f, orig, fwd, side, length, width,
                arch=arch_val + rng.uniform(-0.05, 0.06), cup=0.09,
                thickness=0.004, nu=2, nv=4, jitter=_jit(idx_box),
            )

    bmesh.ops.recalc_face_normals(bm_f, faces=list(bm_f.faces))
    bmesh.ops.triangulate(bm_f, faces=list(bm_f.faces), quad_method="FIXED", ngon_method="EAR_CLIP")

    bark_imgs = ba.build_blender_maps(
        ba.paint_bark_atlas(seed=seed + 13, size=1024, bark_srgb=(0.24, 0.17, 0.12), moss_amount=0.52),
        rgba_keys=(),
    )
    pal = {
        "deep": [0.025, 0.095, 0.022],
        "mid": [0.062, 0.205, 0.038],
        "tip": [0.155, 0.330, 0.055],
        "vein": [0.195, 0.355, 0.082],
        "twig": [0.125, 0.095, 0.048],
    }
    fol_imgs = ba.build_blender_maps(
        ba.paint_botanical_atlas("fern_frond", seed=seed + 31, size=1024, palette=pal),
        rgba_keys=("color",),
    )
    _merge_two_mats(
        wood.finish(), bm_f,
        ba.opaque_material(bark_imgs, "Tree Fern Trunk"),
        ba.mask_material(fol_imgs, "Tree Fern Fronds", cutoff=0.45),
        recipe["id"],
    )
