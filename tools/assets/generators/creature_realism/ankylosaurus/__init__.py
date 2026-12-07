"""Creature Realism Ankylosaurus magniventris end-to-end production pipeline (CR05, LOD0-LOD2).

Produces `ankylosaurus_moss`, `ankylosaurus_iron`, and `ankylosaurus_ember` on one shared
anatomical quad-flow base with variant-calibrated biological PBR materials, wet 3D herbivore
eyes (`Material #2`), exact `ankylosaurus_tank_v1` 26-bone rig & 8 tank clips, unit-scale
`socket_saddle`/`socket_rider` nestled in the contoured dorsal cradle, and LOD0/LOD1/LOD2
exports (`<= 16 MiB`).
"""

import bmesh
import bpy
from mathutils import Vector

from generators.ankylosaurus import motion as anky_motion
from generators.ankylosaurus_family import PARENTS
from generators.creature_realism import common
from generators.creature_realism.carnotaurus import _clean_weights_for_export
from generators.creature_realism.herbivores import cage_ops, pipeline as shared_pipe
from generators.paleo import _smaller_maps
from generators.sculpt import bake as baking, rigging

from . import accessories, anatomy, rig_and_weights, sculpt_detail, shading, topology

BODY_TEX_LOD0 = 2048
EYE_TEX_LODS = (512, 256, 128)
BODY_TEX_LOWER = {1: 512, 2: 256}
LOWER_LOD_TRIS = {1: 4500, 2: 1820}


def build(recipe, out_dir=None):
    """Build Creature Realism Ankylosaurus and export LOD0, LOD1 & LOD2 into `out_dir`."""
    anat = recipe.get("sections", recipe).get("anatomy", {})
    appearance = recipe.get("sections", recipe)["appearance"]
    seed = int(recipe.get("seed", 4102))
    target_len = float(anat.get("length_m", 3.70))

    # 1. Exact `ankylosaurus_tank_v1` reference bones & landmarks
    lm = anatomy.reference_frame(anat)
    bones = lm["bones"]
    sc = lm["scale"]

    # 2. Controlled closed-manifold quad-flow cage -> Level 2 & Level 3 high-poly sculpt!
    cage = topology.build_cage(lm, name="Ankylosaurus_Canonical_Cage")
    plate_relief = float(appearance.get("plate_relief", 0.95))
    hp_l2, min_z_l2 = sculpt_detail.sculpt_highpoly(
        cage, lm, plate_relief=plate_relief, subsurf_levels=2, include_tertiary=False, name="Ankylosaurus_HP_L2"
    )
    hp_body, min_z_hp = sculpt_detail.sculpt_highpoly(
        cage, lm, plate_relief=plate_relief, subsurf_levels=3, include_tertiary=True, name="Ankylosaurus_HP_Body"
    )

    for v in cage.data.vertices:
        v.co.z -= min_z_hp
    cage.data.update()
    for v in hp_l2.data.vertices:
        v.co.z += (min_z_l2 - min_z_hp)
    hp_l2.data.update()

    # Project LOD0 cage onto Level-2 sculpted silhouette while protecting horns, beak & foot collars!
    shared_pipe._project_cage_to_highpoly(
        cage,
        hp_l2,
        extra_protected=(
            cage_ops.REGION_HORN,
            cage_ops.REGION_HORN_BASE,
            cage_ops.REGION_BEAK_UPPER,
            cage_ops.REGION_BEAK_LOWER,
        ),
    )
    bpy.data.objects.remove(hp_l2, do_unlink=True)

    # 3. Closed manifold accessories (lateral curved osteoderm blades, 12 hoof-claws, tongue) + wet 3D eyes!
    hp_acc, _ = accessories.build_armor_claws_and_tongue(lm, high_poly=True)
    gr_acc, acc_bone_names = accessories.build_armor_claws_and_tongue(lm, high_poly=False)
    gr_eyes_l0 = accessories.build_eyeballs(lm, name="Ankylosaurus_Eyes_L0", segs=14, rings=8)
    gr_eyes_l1 = accessories.build_eyeballs(lm, name="Ankylosaurus_Eyes_L1", segs=10, rings=6)
    gr_eyes_l2 = accessories.build_eyeballs(lm, name="Ankylosaurus_Eyes_L2", segs=8, rings=5)

    for obj in (hp_acc, gr_acc, gr_eyes_l0, gr_eyes_l1, gr_eyes_l2):
        for v in obj.data.vertices:
            v.co.z -= min_z_hp
        obj.data.update()

    shift_z = Vector((0.0, 0.0, -min_z_hp))
    bones = {
        k: (v[0] if k == "root" else v[0] + shift_z, v[1] if k == "root" else v[1] + shift_z)
        for k, v in bones.items()
    }
    lm["bones"] = bones
    old_xf = lm["xf"]
    lm["xf"] = lambda pt, _f=old_xf, _dz=shift_z: _f(pt) + _dz
    for k in ("skull_base", "snout", "eye_center_l", "eye_center_r", "mouth_corner", "mouth_tip", "club_center"):
        if k in lm and isinstance(lm[k], Vector):
            lm[k] = lm[k] + shift_z
    lm["horn_stations"] = tuple(
        [(cp + shift_z, tang, rad, tv) for cp, tang, rad, tv in st]
        for st in lm["horn_stations"]
    )

    # Calibrate uniform length scale so final grounded mesh hits exact `anatomy.length_m` (3.70 m)!
    ys = [v.co.y for v in hp_body.data.vertices] + [v.co.y for v in hp_acc.data.vertices]
    cur_len = max(ys) - min(ys)
    if cur_len > 1.0 and abs(cur_len - target_len) > 0.006:
        ls = target_len / cur_len
        for obj in (cage, hp_body, hp_acc, gr_acc, gr_eyes_l0, gr_eyes_l1, gr_eyes_l2):
            for v in obj.data.vertices:
                v.co *= ls
            obj.data.update()
        bones = {
            k: (v[0] if k == "root" else v[0] * ls, v[1] if k == "root" else v[1] * ls)
            for k, v in bones.items()
        }
        lm["bones"] = bones
        sc *= ls
        lm["scale"] = sc
        prev_xf = lm["xf"]
        lm["xf"] = lambda pt, _f=prev_xf, _s=ls: _f(pt) * _s
        lm["club_neck_y"] *= ls
        for k in ("skull_base", "snout", "eye_center_l", "eye_center_r", "mouth_corner", "mouth_tip", "club_center"):
            if k in lm and isinstance(lm[k], Vector):
                lm[k] = lm[k] * ls
        lm["horn_stations"] = tuple(
            [(cp * ls, tang, rad * ls, tv) for cp, tang, rad, tv in st]
            for st in lm["horn_stations"]
        )

    # 4. Tag semantic zones & attach biological Cycles shaders to High-Poly source!
    shading.tag_highpoly_zones(hp_body, lm)
    shading.tag_accessories_kind(hp_acc)
    hp_skin_mat = shading.skin_material(appearance, lm, seed=seed)
    hp_acc_mat = shading.accessories_material(appearance, lm, seed=seed)
    hp_body.data.materials.append(hp_skin_mat)
    hp_acc.data.materials.append(hp_acc_mat)

    eye_mats = [shading.build_eye_material(appearance, size=sz) for sz in EYE_TEX_LODS]
    gr_eyes_l0.data.materials.append(eye_mats[0])
    gr_eyes_l1.data.materials.append(eye_mats[1])
    gr_eyes_l2.data.materials.append(eye_mats[2])

    # 5. Compute semantic skin weights & attach vertex groups BEFORE join (carries cleanly to LOD1/LOD2!)
    body_weights = rig_and_weights.compute_body_weights(cage, bones, lm)
    bm_acc = bmesh.new()
    bm_acc.from_mesh(gr_acc.data)
    bl = bm_acc.verts.layers.int.get("cr_bone_id")
    acc_weights = [[(acc_bone_names[v[bl]], 1.0)] for v in bm_acc.verts]
    bm_acc.free()

    shared_pipe._attach_vgroups(cage, body_weights)
    shared_pipe._attach_vgroups(gr_acc, acc_weights)
    for eo in (gr_eyes_l0, gr_eyes_l1, gr_eyes_l2):
        shared_pipe._attach_vgroups(eo, [[("head", 1.0)] for _ in range(len(eo.data.vertices))])

    acc_start_face = len(cage.data.polygons)
    acc_start_vert = len(cage.data.vertices)

    # Join Body + Lateral Osteoderm Blades/Claws/Tongue into ONE baked mesh
    bpy.ops.object.select_all(action="DESELECT")
    cage.select_set(True)
    gr_acc.select_set(True)
    bpy.context.view_layer.objects.active = cage
    bpy.ops.object.join()
    cage.name = "ankylosaurus_body"

    # 6. Clamshell UV unwrap (head/beak/horns boosted 1.55x!) + adaptive bake cage + 2048px Cycles OptiX bake!
    for eo in (gr_eyes_l0, gr_eyes_l1, gr_eyes_l2):
        eo.hide_render = True
    neck_split_y = float(bones["spine_02"][1].y)
    tail_split_y = float(bones["tail_02"][0].y)
    shared_pipe._unwrap_gameready(cage, acc_start_face, neck_split_y, tail_split_y, head_boost=1.55)
    bake_cage = shared_pipe._build_bake_cage(cage, acc_start_vert, scale_hint=sc * 0.62)
    _, maps_lod0 = shared_pipe._bake_body_maps(
        cage, [hp_body, hp_acc], bake_cage, "Ankylosaurus_CR_Skin", ao_dist=0.26 * sc, size=BODY_TEX_LOD0
    )

    for obj in (hp_body, hp_acc, bake_cage):
        bpy.data.objects.remove(obj, do_unlink=True)
    for eo in (gr_eyes_l0, gr_eyes_l1, gr_eyes_l2):
        eo.hide_render = False

    # 7. Create LOD1 and LOD2 preserving exact accessory & body weights through Decimate + 3D Eyes!
    lower_lods = []
    for lod_idx, eye_lod, eye_mat in ((1, gr_eyes_l1, eye_mats[1]), (2, gr_eyes_l2, eye_mats[2])):
        body_copy = cage.copy()
        body_copy.data = cage.data.copy()
        body_copy.name = f"Ankylosaurus_Body_LOD{lod_idx}"
        bpy.context.collection.objects.link(body_copy)

        # On distant LOD2, drop internal tongue (`cr_acc_kind == 3`) before decimation so all tris
        # stay on the armored carapace, 4 skull horns, lateral spines, tail club & feet!
        if lod_idx == 2:
            bm_strip = bmesh.new()
            bm_strip.from_mesh(body_copy.data)
            kl = bm_strip.faces.layers.int.get("cr_acc_kind")
            if kl is not None:
                drop_fs = [f for f in bm_strip.faces if f[kl] == 3]
                if drop_fs:
                    bmesh.ops.delete(bm_strip, geom=drop_fs, context="FACES")
                    bm_strip.to_mesh(body_copy.data)
                    body_copy.data.update()
            bm_strip.free()

        eye_tris = sum(max(1, len(p.vertices) - 2) for p in eye_lod.data.polygons)
        target_body_tris = max(600, LOWER_LOD_TRIS[lod_idx] - eye_tris)
        cur_tris = sum(max(1, len(p.vertices) - 2) for p in body_copy.data.polygons)
        if cur_tris > target_body_tris:
            mod = body_copy.modifiers.new("Decimate", "DECIMATE")
            mod.ratio = max(0.05, min(1.0, target_body_tris / cur_tris))
            mod.use_collapse_triangulate = True
            bpy.context.view_layer.objects.active = body_copy
            bpy.ops.object.modifier_apply(modifier=mod.name)

        small_maps = _smaller_maps(maps_lod0, BODY_TEX_LOWER[lod_idx], lod_idx)
        body_mat_l = baking.runtime_material(small_maps)
        body_mat_l.name = f"Ankylosaurus_Skin_LOD{lod_idx}"
        body_copy.data.materials.clear()
        body_copy.data.materials.append(body_mat_l)

        eye_lod.data.materials.clear()
        eye_lod.data.materials.append(eye_mat)

        bpy.ops.object.select_all(action="DESELECT")
        body_copy.select_set(True)
        eye_lod.select_set(True)
        bpy.context.view_layer.objects.active = body_copy
        bpy.ops.object.join()
        body_copy.name = f"Ankylosaurus_LOD{lod_idx}"
        shared_pipe._triangulate_clean(body_copy)
        lower_lods.append((lod_idx, body_copy))

    # 8. Join glossy wet 3D Eyes (`Material #2 = Ankylosaurus_Eye`) onto LOD0
    bpy.ops.object.select_all(action="DESELECT")
    cage.select_set(True)
    gr_eyes_l0.select_set(True)
    bpy.context.view_layer.objects.active = cage
    bpy.ops.object.join()
    cage.name = "Ankylosaurus_LOD0"
    shared_pipe._triangulate_clean(cage)

    # 9. Build `asset_root`, exact 26-bone rig, normalize weights (<=4 influences!), sockets & 8 clips!
    root = bpy.data.objects.new("asset_root", None)
    bpy.context.collection.objects.link(root)
    armature = rigging.create(root, bones, PARENTS, "Ankylosaurus")

    all_lods = [(0, cage), *lower_lods]
    for _, mesh_obj in all_lods:
        clean_w = _clean_weights_for_export(shared_pipe._extract_vgroups(mesh_obj), PARENTS)
        mesh_obj.vertex_groups.clear()
        rigging.bind(mesh_obj, armature, clean_w, PARENTS, "Ankylosaurus")

    rig_and_weights.place_sockets(armature, cage, bones)
    anky_motion.bake(armature, bones, sc)

    bpy.ops.outliner.orphans_purge(do_local_ids=True, do_linked_ids=True, do_recursive=True)

    if out_dir is not None:
        return common.export_lod_series(all_lods, out_dir)
    return {}
