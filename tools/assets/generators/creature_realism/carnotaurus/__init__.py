"""Creature Realism Carnotaurus sastrei end-to-end production pipeline (CR04, LOD0-LOD2).

Produces `carnotaurus_forest`, `carnotaurus_crimson`, and `carnotaurus_obsidian` on one
shared anatomical quad-flow base with variant-calibrated biological PBR materials, wet 3D
predator eyes (`Material #2`), exact `carnotaurus_heavy_v1` 30-bone rig & v0.9.3 clips,
unit-scale `socket_saddle`/`socket_rider`, and clean LOD0/LOD1/LOD2 exports (`<= 16 MiB`).
"""

from pathlib import Path

import bmesh
import bpy
from mathutils import Vector

from generators.carnotaurus_family import PARENTS
from generators.creature_realism import common
from generators.creature_realism.herbivores import cage_ops, pipeline as shared_pipe
from generators.creature_realism.raptor import shading as raptor_shading
from generators.paleo import _smaller_maps
from generators.sculpt import bake as baking, rigging

from . import accessories, anatomy, rig_and_weights, sculpt_detail, shading, topology

BODY_TEX_LOD0 = 2048
EYE_TEX_LODS = (512, 256, 128)
BODY_TEX_LOWER = {1: 512, 2: 256}
LOWER_LOD_TRIS = {1: 4500, 2: 1820}


def _clean_weights_for_export(raw_w, parents):
    """Strictly enforce `<= 4` normalized influences `>= 0.015` (especially after LOD Decimate)."""
    clean_w = []
    for row in raw_w:
        row.sort(key=lambda pair: -pair[1])
        row = [(bn, w) for bn, w in row[:4] if w > 0.0 and bn in parents and bn != "root"]
        if not row:
            row = [("pelvis", 1.0)]
        tot = sum(w for _, w in row)
        row = [(bn, w / tot) for bn, w in row if w / tot >= 0.015]
        if not row:
            row = [("pelvis", 1.0)]
        tot = sum(w for _, w in row)
        clean_w.append([(bn, w / tot) for bn, w in row])
    return clean_w


def build(recipe, out_dir=None):
    """Build Creature Realism Carnotaurus and export LOD0, LOD1 & LOD2 into `out_dir`."""
    anat = recipe.get("sections", recipe).get("anatomy", {})
    appearance = recipe.get("sections", recipe)["appearance"]
    seed = int(recipe.get("seed", 3102))
    target_h = float(anat.get("height_m", 2.25))

    # 1. Exact `carnotaurus_heavy_v1` reference bones & landmarks
    lm = anatomy.reference_frame(anat)
    bones = lm["bones"]
    sc = lm["scale"]

    # 2. Controlled closed-manifold quad-flow cage -> Level 2 & Level 3 high-poly sculpt!
    cage = topology.build_cage(lm, name="Carnotaurus_Canonical_Cage")
    muscle_def = float(appearance.get("muscle_definition", 0.90))
    hp_l2, min_z_l2 = sculpt_detail.sculpt_highpoly(
        cage, lm, muscle_def=muscle_def, subsurf_levels=2, include_tertiary=False, name="Carnotaurus_HP_L2"
    )
    hp_body, min_z_hp = sculpt_detail.sculpt_highpoly(
        cage, lm, muscle_def=muscle_def, subsurf_levels=3, include_tertiary=True, name="Carnotaurus_HP_Body"
    )

    # Re-ground cage & hp_l2 cleanly to exact `min_z_hp`
    for v in cage.data.vertices:
        v.co.z -= min_z_hp
    cage.data.update()
    for v in hp_l2.data.vertices:
        v.co.z += (min_z_l2 - min_z_hp)
    hp_l2.data.update()

    # Project LOD0 cage onto Level 2 anatomical silhouette with collar/horn protection!
    shared_pipe._project_cage_to_highpoly(
        cage, hp_l2, extra_protected=(cage_ops.REGION_HORN, cage_ops.REGION_HORN_BASE)
    )
    bpy.data.objects.remove(hp_l2, do_unlink=True)

    # 3. Closed manifold accessories (teeth, grooved claws, tongue) + wet 3D predator eyeballs!
    hp_acc, _ = accessories.build_keratin_and_tongue(lm, high_poly=True)
    gr_acc, acc_bone_names = accessories.build_keratin_and_tongue(lm, high_poly=False)
    gr_eyes_l0 = accessories.build_eyeballs(lm, name="Carnotaurus_Eyes_L0", segs=16, rings=10)
    gr_eyes_l1 = accessories.build_eyeballs(lm, name="Carnotaurus_Eyes_L1", segs=10, rings=6)
    gr_eyes_l2 = accessories.build_eyeballs(lm, name="Carnotaurus_Eyes_L2", segs=8, rings=5)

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
    for k in ("skull_base", "snout", "eye_center_l", "eye_center_r", "mouth_corner", "mouth_tip"):
        if k in lm and isinstance(lm[k], Vector):
            lm[k] = lm[k] + shift_z
    for h_key in ("horn_l_stations", "horn_r_stations"):
        lm[h_key] = [(cp + shift_z, tang, rad, tv) for cp, tang, rad, tv in lm[h_key]]

    # Calibrate uniform height scale so final grounded mesh hits exact `anatomy.height_m` (2.25 m)!
    cur_max_z = max(v.co.z for v in hp_body.data.vertices)
    if cur_max_z > 0.5 and abs(cur_max_z - target_h) > 0.004:
        hs = target_h / cur_max_z
        for obj in (cage, hp_body, hp_acc, gr_acc, gr_eyes_l0, gr_eyes_l1, gr_eyes_l2):
            for v in obj.data.vertices:
                v.co *= hs
            obj.data.update()
        bones = {
            k: (v[0] if k == "root" else v[0] * hs, v[1] if k == "root" else v[1] * hs)
            for k, v in bones.items()
        }
        lm["bones"] = bones
        sc *= hs
        lm["scale"] = sc
        for k in ("skull_base", "snout", "eye_center_l", "eye_center_r", "mouth_corner", "mouth_tip"):
            if k in lm and isinstance(lm[k], Vector):
                lm[k] = lm[k] * hs
        for h_key in ("horn_l_stations", "horn_r_stations"):
            lm[h_key] = [(cp * hs, tang, rad * hs, tv) for cp, tang, rad, tv in lm[h_key]]

    # 4. Tag semantic zones & attach biological Cycles shaders to High-Poly source
    shading.tag_highpoly_zones(hp_body, lm)
    raptor_shading.tag_accessories_kind(hp_acc)
    hp_skin_mat = shading.skin_material(appearance, lm, seed=seed)
    hp_acc_mat = raptor_shading.accessories_material(appearance)
    hp_body.data.materials.append(hp_skin_mat)
    hp_acc.data.materials.append(hp_acc_mat)

    eye_mats = [shading.build_eye_material(appearance, size=sz) for sz in EYE_TEX_LODS]
    gr_eyes_l0.data.materials.append(eye_mats[0])
    gr_eyes_l1.data.materials.append(eye_mats[1])
    gr_eyes_l2.data.materials.append(eye_mats[2])

    # 5. Compute semantic skin weights & attach as vertex groups BEFORE joining (carries cleanly to LOD1/LOD2!)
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

    # Join Body + Teeth/Claws/Tongue into ONE baked mesh
    bpy.ops.object.select_all(action="DESELECT")
    cage.select_set(True)
    gr_acc.select_set(True)
    bpy.context.view_layer.objects.active = cage
    bpy.ops.object.join()
    cage.name = "carnotaurus_body"

    # 6. Clamshell UV unwrap (head/horns boosted 1.60x!) + adaptive bake cage + 2048px Cycles OptiX bake!
    for eo in (gr_eyes_l0, gr_eyes_l1, gr_eyes_l2):
        eo.hide_render = True
    neck_split_y = float(bones["spine_02"][1].y)
    tail_split_y = float(bones["tail_03"][0].y)
    shared_pipe._unwrap_gameready(cage, acc_start_face, neck_split_y, tail_split_y, head_boost=1.60)
    bake_cage = shared_pipe._build_bake_cage(cage, acc_start_vert, scale_hint=sc)
    _, maps_lod0 = shared_pipe._bake_body_maps(
        cage, [hp_body, hp_acc], bake_cage, "Carnotaurus_CR_Skin", ao_dist=0.30 * sc, size=BODY_TEX_LOD0
    )

    for obj in (hp_body, hp_acc, bake_cage):
        bpy.data.objects.remove(obj, do_unlink=True)
    for eo in (gr_eyes_l0, gr_eyes_l1, gr_eyes_l2):
        eo.hide_render = False

    # 7. Create LOD1 and LOD2 preserving exact accessory & body vertex groups through Decimate + 3D Eyes!
    lower_lods = []
    for lod_idx, eye_lod, eye_mat in ((1, gr_eyes_l1, eye_mats[1]), (2, gr_eyes_l2, eye_mats[2])):
        body_copy = cage.copy()
        body_copy.data = cage.data.copy()
        body_copy.name = f"Carnotaurus_Body_LOD{lod_idx}"
        bpy.context.collection.objects.link(body_copy)

        # On distant LOD2, drop tiny internal mouth teeth/tongue (`cr_acc_kind in (1, 3)`) before decimation
        # so aggressive triangle reduction never pinches 6-sided tooth cones into non-manifold edges
        # and allocates 100% of the LOD2 budget to the body, horns, claws & eyes!
        if lod_idx == 2:
            bm_strip = bmesh.new()
            bm_strip.from_mesh(body_copy.data)
            kl = bm_strip.faces.layers.int.get("cr_acc_kind")
            if kl is not None:
                drop_fs = [f for f in bm_strip.faces if f[kl] in (1, 3)]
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
        body_mat_l.name = f"Carnotaurus_Skin_LOD{lod_idx}"
        body_copy.data.materials.clear()
        body_copy.data.materials.append(body_mat_l)

        eye_lod.data.materials.clear()
        eye_lod.data.materials.append(eye_mat)

        bpy.ops.object.select_all(action="DESELECT")
        body_copy.select_set(True)
        eye_lod.select_set(True)
        bpy.context.view_layer.objects.active = body_copy
        bpy.ops.object.join()
        body_copy.name = f"Carnotaurus_LOD{lod_idx}"
        shared_pipe._triangulate_clean(body_copy)
        lower_lods.append((lod_idx, body_copy))

    # 8. Join glossy wet 3D Eyes (`Material #2 = Carnotaurus_Eye`) onto LOD0
    bpy.ops.object.select_all(action="DESELECT")
    cage.select_set(True)
    gr_eyes_l0.select_set(True)
    bpy.context.view_layer.objects.active = cage
    bpy.ops.object.join()
    cage.name = "Carnotaurus_LOD0"
    shared_pipe._triangulate_clean(cage)

    # 9. Build `asset_root`, exact 30-bone rig, normalize weights (<=4 influences!), sockets & clips!
    root = bpy.data.objects.new("asset_root", None)
    bpy.context.collection.objects.link(root)
    armature = rigging.create(root, bones, PARENTS, "Carnotaurus")

    all_lods = [(0, cage), *lower_lods]
    for _, mesh_obj in all_lods:
        clean_w = _clean_weights_for_export(shared_pipe._extract_vgroups(mesh_obj), PARENTS)
        mesh_obj.vertex_groups.clear()
        rigging.bind(mesh_obj, armature, clean_w, PARENTS, "Carnotaurus")

    rig_and_weights.place_sockets(armature, cage, bones)
    from generators.carnotaurus import motion as carno_motion
    carno_motion.bake(armature, bones, sc)

    bpy.ops.outliner.orphans_purge(do_local_ids=True, do_linked_ids=True, do_recursive=True)

    if out_dir is not None:
        return common.export_lod_series(all_lods, out_dir)
    return {}
