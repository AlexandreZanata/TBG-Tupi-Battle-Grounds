"""Creature Realism Tyrannosaurus rex end-to-end production pipeline (Boss + Playable Mount).

Upgrades BOTH:
  - `tyrannosaurus_rex` (`theropod_colossal_v1`, 13.13 m colossal wild boss, LOD0..LOD3 + skins)
  - `tyrannosaurus_mount` (`tyrannosaurus_mount_v1`, 7.40 m playable apex mount, LOD0..LOD2 + saddle sockets)

using our unified Raptor-grade Creature Realism methodology:
  1. Controlled closed-manifold quad-flow BMesh cage (`topology.py`) -> L3 3-pass sculpt (`sculpt_detail.py`)
  2. Multi-zone biological Cycles shader (`shading.py` + `skin_biology.py`) + wet 3D golden-amber eyes
  3. Clamshell open-disk UV unwrap (head/brow 1.65x texel boost) + adaptive bake cage
  4. 2048 px Cycles OptiX GPU PBR bake (2048 Albedo, 2048 Normal, 1024 ORM) + `skin_finish.finish()`
  5. Clean LOD series (`<= 10000 / 5000 / 2000 [/ 600]` tris, `<= 16 MiB` total, `0` findings!)
"""

from pathlib import Path

import bmesh
import bpy
from mathutils import Vector

from generators import theropod_colossal_family as family
from generators.creature_realism import common, contacts, titan_variants
from generators.creature_realism.herbivores import cage_ops, pipeline as shared_pipe
from generators.creature_realism.raptor import shading as raptor_shading
from generators.paleo import _smaller_maps
from generators.sculpt import bake as baking

from . import accessories, anatomy, motion, rig_and_weights, sculpt_detail, shading, topology

SOURCE = Path(__file__).resolve().parents[5] / "asset_source/creature_realism/tyrannosaurus"
BODY_TEX_LOD0 = 2048
EYE_TEX_LODS = (512, 256, 128, 64)
BODY_TEX_LOWER = {1: 512, 2: 256, 3: 128}
LOWER_LOD_TRIS = {1: 4500, 2: 1820, 3: 540}


def _clean_weights_for_export(raw_w, parents):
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


def _eye_weights(eye_obj):
    """Weight left eyeball strictly to `eye_l` and right eyeball to `eye_r`."""
    return [[("eye_l" if v.co.x >= 0.0 else "eye_r", 1.0)] for v in eye_obj.data.vertices]


def build(recipe, out_dir=None):
    """Build hyperrealistic Creature Realism Tyrannosaurus (wild boss or playable mount)."""
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.context.preferences.filepaths.save_version = 0
    scene = bpy.context.scene
    scene.unit_settings.system = "METRIC"
    scene.unit_settings.scale_length = 1.0
    scene.render.fps = 30

    SOURCE.mkdir(parents=True, exist_ok=True)
    asset_id = recipe["id"]
    mount_mode = recipe.get("template") == family.MOUNT_TEMPLATE
    appearance = recipe["sections"]["appearance"]
    seed = int(recipe.get("seed", 4201))
    scar_strength = float(appearance.get("scar_strength", 0.55))

    # 1. Exact 34-bone landmarks scaled cleanly to `anatomy.length_m` (13.13 m boss / 7.40 m mount)
    lm = anatomy.reference_frame(recipe)
    bones = lm["bones"]
    sc = lm["scale"]

    # 2. Controlled closed-manifold quad-flow cage -> L2 silhouette & L3 detailed High-Poly Sculpt
    cage = topology.build_cage(lm, name="Tyrannosaurus_Canonical_Cage")
    hp_l2, min_z_l2 = sculpt_detail.sculpt_highpoly(
        cage, lm, scar_strength=scar_strength, subsurf_levels=2, include_tertiary=False, name="Tyrannosaurus_HP_L2"
    )
    hp_body, min_z_hp = sculpt_detail.sculpt_highpoly(
        cage, lm, scar_strength=scar_strength, subsurf_levels=3, include_tertiary=True, name="Tyrannosaurus_HP_Body"
    )

    # Re-ground cage & hp_l2 cleanly to exact `min_z_hp`
    for v in cage.data.vertices:
        v.co.z -= min_z_hp
    cage.data.update()
    for v in hp_l2.data.vertices:
        v.co.z += (min_z_l2 - min_z_hp)
    hp_l2.data.update()

    # Project LOD0 cage onto Level 2 anatomy while guarding fine eye/nostril/brow collars!
    shared_pipe._project_cage_to_highpoly(cage, hp_l2, extra_protected=(cage_ops.REGION_HORN_BASE,))
    bpy.data.objects.remove(hp_l2, do_unlink=True)

    # 3. Closed-manifold teeth, talons, hand claws, tongue + wet 3D binocular eyeballs
    lod_indices = (0, 1, 2) if mount_mode else (0, 1, 2, 3)
    hp_acc, _ = accessories.build_keratin_and_tongue(lm, high_poly=True)
    gr_acc, acc_bone_names = accessories.build_keratin_and_tongue(lm, high_poly=False)
    eye_specs = {0: (16, 10), 1: (10, 6), 2: (8, 5), 3: (6, 4)}
    gr_eyes = {
        lod: accessories.build_eyeballs(lm, name=f"Tyrannosaurus_Eyes_L{lod}", segs=eye_specs[lod][0], rings=eye_specs[lod][1])
        for lod in lod_indices
    }

    shift_z = Vector((0.0, 0.0, -min_z_hp))
    for obj in (hp_acc, gr_acc, *gr_eyes.values()):
        for v in obj.data.vertices:
            v.co.z -= min_z_hp
        obj.data.update()

    bones = {
        k: (v[0] if k == "root" else v[0] + shift_z, v[1] if k == "root" else v[1] + shift_z)
        for k, v in bones.items()
    }
    lm["bones"] = bones
    for k in ("skull_base", "snout", "eye_center_l", "eye_center_r", "mouth_corner", "mouth_tip"):
        if k in lm and isinstance(lm[k], Vector):
            lm[k] = lm[k] + shift_z

    # 4. Tag semantic zones & attach Raptor-grade biological Cycles shaders to High-Poly source
    shading.tag_highpoly_zones(hp_body, lm)
    raptor_shading.tag_accessories_kind(hp_acc)
    hp_skin_mat = shading.skin_material(appearance, lm, seed=seed)
    hp_acc_mat = raptor_shading.accessories_material(appearance)
    hp_body.data.materials.append(hp_skin_mat)
    hp_acc.data.materials.append(hp_acc_mat)

    eye_mats = {lod: shading.build_eye_material(appearance, size=EYE_TEX_LODS[lod]) for lod in lod_indices}
    for lod, eo in gr_eyes.items():
        eo.data.materials.append(eye_mats[lod])

    if asset_id == "tyrannosaurus_rex":
        bpy.ops.wm.save_as_mainfile(filepath=str(SOURCE / "tyrannosaurus_highpoly.blend"), compress=True)

    # 5. Compute semantic skin weights & attach as vertex groups BEFORE joining!
    body_weights = rig_and_weights.compute_body_weights(cage, bones, lm)
    bm_acc = bmesh.new()
    bm_acc.from_mesh(gr_acc.data)
    bl = bm_acc.verts.layers.int.get("cr_bone_id")
    acc_weights = [[(acc_bone_names[v[bl]], 1.0)] for v in bm_acc.verts]
    bm_acc.free()

    shared_pipe._attach_vgroups(cage, body_weights)
    shared_pipe._attach_vgroups(gr_acc, acc_weights)
    for eo in gr_eyes.values():
        shared_pipe._attach_vgroups(eo, _eye_weights(eo))

    acc_start_face = len(cage.data.polygons)
    acc_start_vert = len(cage.data.vertices)

    # Join Body + Teeth/Claws/Tongue into ONE baked mesh
    bpy.ops.object.select_all(action="DESELECT")
    cage.select_set(True)
    gr_acc.select_set(True)
    bpy.context.view_layer.objects.active = cage
    bpy.ops.object.join()
    cage.name = "tyrannosaurus_body"

    # 6. Clamshell UV unwrap (head/brow boosted 1.65x!) + adaptive bake cage + 2048 px Cycles OptiX bake!
    for eo in gr_eyes.values():
        eo.hide_render = True
    neck_split_y = float(bones["spine_03"][1].y)
    tail_split_y = float(bones["tail_02"][0].y)
    shared_pipe._unwrap_gameready(cage, acc_start_face, neck_split_y, tail_split_y, head_boost=1.65)
    bake_cage = shared_pipe._build_bake_cage(cage, acc_start_vert, scale_hint=sc * 1.75)
    _, maps_lod0 = shared_pipe._bake_body_maps(
        cage, [hp_body, hp_acc], bake_cage, "Tyrannosaurus_CR_Skin", ao_dist=0.55 * sc, size=BODY_TEX_LOD0
    )

    for obj in (hp_body, hp_acc, bake_cage):
        bpy.data.objects.remove(obj, do_unlink=True)
    for eo in gr_eyes.values():
        eo.hide_render = False

    # 7. Create LOD1..LOD2 (or LOD3 for wild boss) cleanly, preserving UVs, 2 materials & outward winding!
    lower_lods = []
    for lod_idx in lod_indices[1:]:
        body_copy = cage.copy()
        body_copy.data = cage.data.copy()
        body_copy.name = f"{asset_id}_body_lod{lod_idx}"
        bpy.context.collection.objects.link(body_copy)

        if lod_idx >= 2:
            bm_strip = bmesh.new()
            bm_strip.from_mesh(body_copy.data)
            kl = bm_strip.faces.layers.int.get("cr_acc_kind")
            if kl is not None:
                drop_kinds = (1, 2, 3) if lod_idx >= 3 else (1, 3)
                drop_fs = [f for f in bm_strip.faces if f[kl] in drop_kinds]
                if drop_fs:
                    bmesh.ops.delete(bm_strip, geom=drop_fs, context="FACES")
                    bm_strip.to_mesh(body_copy.data)
                    body_copy.data.update()
            bm_strip.free()

        eye_lod = gr_eyes[lod_idx]
        eye_tris = sum(max(1, len(p.vertices) - 2) for p in eye_lod.data.polygons)
        target_body_tris = max(240, LOWER_LOD_TRIS[lod_idx] - eye_tris)
        cur_tris = sum(max(1, len(p.vertices) - 2) for p in body_copy.data.polygons)
        if cur_tris > target_body_tris:
            mod = body_copy.modifiers.new("Decimate", "DECIMATE")
            mod.ratio = max(0.03, min(1.0, target_body_tris / cur_tris))
            mod.use_collapse_triangulate = True
            bpy.context.view_layer.objects.active = body_copy
            bpy.ops.object.modifier_apply(modifier=mod.name)

        small_maps = _smaller_maps(maps_lod0, BODY_TEX_LOWER[lod_idx], lod_idx)
        body_mat_l = baking.runtime_material(small_maps)
        body_mat_l.name = f"Tyrannosaurus_CR_Skin_L{lod_idx}"
        body_copy.data.materials.clear()
        body_copy.data.materials.append(body_mat_l)

        eye_lod.data.materials.clear()
        eye_lod.data.materials.append(eye_mats[lod_idx])

        bpy.ops.object.select_all(action="DESELECT")
        body_copy.select_set(True)
        eye_lod.select_set(True)
        bpy.context.view_layer.objects.active = body_copy
        bpy.ops.object.join()
        body_copy.name = f"Tyrannosaurus_LOD{lod_idx}"
        shared_pipe._triangulate_clean(body_copy)
        lower_lods.append((lod_idx, body_copy))

    # 8. Join glossy wet 3D Eyes (`Material #2`) onto LOD0 (cap cleanly <= 9800 tris if needed!)
    eye0 = gr_eyes[0]
    eye0_tris = sum(max(1, len(p.vertices) - 2) for p in eye0.data.polygons)
    cur0_tris = sum(max(1, len(p.vertices) - 2) for p in cage.data.polygons)
    if cur0_tris + eye0_tris > 9800:
        mod0 = cage.modifiers.new("Decimate", "DECIMATE")
        mod0.ratio = max(0.5, (9700 - eye0_tris) / max(cur0_tris, 1))
        mod0.use_collapse_triangulate = True
        bpy.context.view_layer.objects.active = cage
        bpy.ops.object.modifier_apply(modifier=mod0.name)
    bpy.ops.object.select_all(action="DESELECT")
    cage.select_set(True)
    eye0.select_set(True)
    bpy.context.view_layer.objects.active = cage
    bpy.ops.object.join()
    cage.name = "Tyrannosaurus_LOD0"
    shared_pipe._triangulate_clean(cage)

    lods = [(0, cage), *lower_lods]

    # 9. Build exact 34-bone armature, bind all LODs with normalized <=4 weights, sockets & clips!
    root = bpy.data.objects.new("asset_root", None)
    bpy.context.collection.objects.link(root)
    arm = rig_and_weights.create_armature(root, bones)
    for _, obj in lods:
        clean_w = _clean_weights_for_export(shared_pipe._extract_vgroups(obj), family.PARENTS)
        obj.vertex_groups.clear()
        shared_pipe._attach_vgroups(obj, clean_w)
        obj.parent = arm
        mod = obj.modifiers.new("Tyrannosaurus Skin", "ARMATURE")
        mod.object = arm
        common.finalize_game_mesh(obj)

    rig_and_weights.attach_sockets(arm, lods[0][1], lm, seat_lift=0.040 if mount_mode else 0.0)
    motion.bake(arm, bones, scale=sc, mount_mode=mount_mode)
    if asset_id == "tyrannosaurus_rex":
        contacts.publish(asset_id, out_dir)

    bpy.ops.outliner.orphans_purge(do_local_ids=True, do_linked_ids=True, do_recursive=True)
    if asset_id == "tyrannosaurus_rex":
        bpy.ops.wm.save_as_mainfile(filepath=str(SOURCE / "tyrannosaurus_canonical_gameready.blend"), compress=True)
        if out_dir is not None:
            titan_variants.export(asset_id, lods, out_dir)
    if out_dir is not None:
        return common.export_lod_series(lods, out_dir)
    return {}
