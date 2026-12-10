"""Creature Realism Brontosaurus excelsus end-to-end production pipeline (Boss + Playable Mount).

Upgrades BOTH:
  - `ancestral_brontosaurus` (`sauropod_colossal_v1`, 30.0 m colossal wild boss, LOD0..LOD3 + skins)
  - `brontosaurus_mount` (`brontosaurus_mount_v1`, 12.6 m majestic playable mount, LOD0..LOD2 + saddle sockets)

using our unified Raptor-grade Creature Realism methodology:
  1. Controlled closed-manifold quad-flow cage (`topology.py`) -> L3 3-pass sculpt (`sculpt_detail.py`)
  2. Multi-zone Raptor-grade biological shader (`shading.py` + `skin_biology.py`) + wet 3D oval-pupil eyes
  3. Head-boosted UV unwrap + adaptive bake cage -> 2048 px Cycles OptiX PBR bake + `skin_finish.finish()`
  4. Clean LOD series (`<= 10000 / 5000 / 2000 [/ 600]` tris, `<= 16 MiB` total, `0` findings!)
"""

from pathlib import Path

import bmesh
import bpy
from mathutils import Vector

from generators import sauropod_colossal_family as family
from generators.creature_realism import common, contacts, titan_hide as hide, titan_variants
from generators.creature_realism.herbivores import pipeline as shared_pipe
from generators.paleo import _smaller_maps
from generators.sculpt import bake as baking

from . import (
    accessories,
    anatomy,
    motion,
    rig_and_weights,
    sculpt_detail,
    shading,
    topology,
)

BODY_TEX_LOD0 = 2048
EYE_TEX_LODS = (512, 256, 128, 64)
BODY_TEX_LOWER = {1: 512, 2: 256, 3: 128}
LOWER_LOD_TRIS = {1: 4500, 2: 1820, 3: 540}
MOUNT_LOD_TRIS = {1: 3440, 2: 1400}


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


def _cap_distal_tail(obj, length):
    """Collapse the nearly collinear last tail rings to one stable point at a distance."""
    mesh = bmesh.new()
    mesh.from_mesh(obj.data)
    tip = max(mesh.verts, key=lambda vert: vert.co.y)
    tip_end = tip.co.copy()
    last_ring = [vert for vert in mesh.verts if tip_end.y - vert.co.y < 0.002 * length]
    if len(last_ring) > 1:
        bmesh.ops.pointmerge(mesh, verts=last_ring, merge_co=tip_end)
        mesh.to_mesh(obj.data)
        obj.data.update()
    mesh.free()


def _discard_collapsed_shells(obj):
    """A decimated tooth can collapse to a loose triangle; keep the real closed shells."""
    mesh = bmesh.new()
    mesh.from_mesh(obj.data)
    unvisited = set(mesh.faces)
    fragments = []
    while unvisited:
        component = []
        stack = [unvisited.pop()]
        while stack:
            face = stack.pop()
            component.append(face)
            for edge in face.edges:
                for neighbor in edge.link_faces:
                    if neighbor in unvisited:
                        unvisited.remove(neighbor)
                        stack.append(neighbor)
        if len(component) < 4:
            fragments.extend(component)
    if fragments:
        bmesh.ops.delete(mesh, geom=fragments, context="FACES")
        mesh.to_mesh(obj.data)
        obj.data.update()
    mesh.free()


def build(recipe, out_dir=None):
    """Build hyperrealistic Creature Realism Brontosaurus (30 m boss or 12.6 m playable mount)."""
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.context.preferences.filepaths.save_version = 0
    scene = bpy.context.scene
    scene.unit_settings.system = "METRIC"
    scene.unit_settings.scale_length = 1.0
    scene.render.fps = 30

    asset_id = recipe["id"]
    seed = int(recipe["seed"])
    mount_mode = recipe.get("template") == family.MOUNT_TEMPLATE
    appearance = recipe["sections"]["appearance"]
    landmarks = anatomy.reference_landmarks(recipe)
    bones = landmarks["bones"]
    p = landmarks["params"]
    L = p["L"]

    repo_root = Path(__file__).resolve().parents[5]
    source_dir = repo_root / "asset_source" / "creature_realism" / "brontosaurus"
    source_dir.mkdir(parents=True, exist_ok=True)

    # 1. Build LOD0 cage + Catmull-Clark L2 silhouette target + L3 detailed High-Poly Sculpt
    cage_0 = topology.build_cage(landmarks, lod=0, name="Brontosaurus_LOD0_Cage")
    hp_l2, min_z_l2 = sculpt_detail.sculpt_highpoly(
        cage_0, landmarks, recipe, subsurf_levels=2, include_tertiary=False, name="Brontosaurus_HP_L2"
    )
    hp_body, min_z_hp = sculpt_detail.sculpt_highpoly(
        cage_0, landmarks, recipe, subsurf_levels=3, include_tertiary=True, name="Brontosaurus_HighPoly_Body"
    )

    for v in cage_0.data.vertices:
        v.co.z -= min_z_hp
    cage_0.data.update()
    for v in hp_l2.data.vertices:
        v.co.z += min_z_l2 - min_z_hp
    hp_l2.data.update()

    # Project LOD0 cage onto L2 anatomical silhouette while protecting fine facial/foot collars
    common.project_cage_to_highpoly(cage_0, hp_l2, anatomy.PROTECTED_SHRINK_REGIONS, protect_weight=0.18)
    bpy.data.objects.remove(hp_l2, do_unlink=True)

    # 2. Closed-manifold keratin claws/teeth/tongue + wet 3D oval-pupil eyeballs across LODs
    lod_indices = (0, 1, 2) if mount_mode else (0, 1, 2, 3)
    hp_acc, acc_bone_names = accessories.build_keratin_and_tongue(
        landmarks, lod=0, name="Brontosaurus_HighPoly_Acc"
    )
    gr_acc, gr_acc_bnames = accessories.build_keratin_and_tongue(
        landmarks, lod=0, name="Brontosaurus_GR_Acc"
    )
    gr_eyes = {
        lod: accessories.build_eyeballs(landmarks, lod=lod, name=f"Brontosaurus_Eyes_L{lod}")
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
    for k, val in list(landmarks.items()):
        if isinstance(val, Vector):
            landmarks[k] = val + shift_z
    landmarks["bones"] = bones

    # 3. Tag semantic zones & attach Raptor-grade `skin_biology` Cycles shader to High-Poly source!
    shading.tag_highpoly_zones(hp_body, landmarks)
    hp_skin_mat = shading.skin_material(appearance, landmarks, seed=seed)
    hard_materials = (
        hide.material("Dentin", (0.46, 0.40, 0.25), 0.42),
        hide.material("Adoral tissue", (0.17, 0.062, 0.048), 0.44),
        hide.material("Keratin", (0.075, 0.055, 0.036), 0.62),
        hp_skin_mat,
        hide.material("Naris", (0.018, 0.014, 0.011), 0.58),
    )

    def _assign_acc_mats(obj):
        for mat in hard_materials:
            obj.data.materials.append(mat)
        kinds = obj.data.attributes["cr_acc_kind"].data
        for poly in obj.data.polygons:
            poly.material_index = kinds[poly.index].value

    hp_body.data.materials.append(hp_skin_mat)
    _assign_acc_mats(hp_acc)

    eye_mats = {lod: shading.build_eye_runtime_material(appearance, px=EYE_TEX_LODS[lod]) for lod in lod_indices}
    for lod, eo in gr_eyes.items():
        eo.data.materials.append(eye_mats[lod])

    if asset_id == "ancestral_brontosaurus":
        bpy.ops.wm.save_as_mainfile(filepath=str(source_dir / "brontosaurus_highpoly.blend"), compress=True)

    # 4. Semantic body & accessory skin weights attached as vertex groups BEFORE joining!
    body_weights = rig_and_weights.compute_body_weights(cage_0, bones, p)
    acc_weights = [
        [(gr_acc_bnames[item.value], 1.0)]
        for item in gr_acc.data.attributes["cr_bone_id"].data
    ]
    shared_pipe._attach_vgroups(cage_0, body_weights)
    shared_pipe._attach_vgroups(gr_acc, acc_weights)
    for eo in gr_eyes.values():
        e_weights = [
            [("eye_l" if item.value == 0 else "eye_r", 1.0)]
            for item in eo.data.attributes["cr_bone_id"].data
        ]
        shared_pipe._attach_vgroups(eo, e_weights)

    # Blender assigns zero to missing face attributes when joining meshes.
    # Zero means tooth on the accessories, so mark the body explicitly before joining.
    skin_kind = cage_0.data.attributes.new("cr_acc_kind", "INT", "FACE")
    skin_kind.data.foreach_set("value", [-1] * len(cage_0.data.polygons))
    acc_start_vert = len(cage_0.data.vertices)
    bpy.ops.object.select_all(action="DESELECT")
    cage_0.select_set(True)
    if len(gr_acc.data.vertices) > 0:
        gr_acc.select_set(True)
    else:
        bpy.data.objects.remove(gr_acc, do_unlink=True)
    bpy.context.view_layer.objects.active = cage_0
    bpy.ops.object.join()
    cage_0.name = "brontosaurus_body"

    # 5. Head-boosted UV unwrap + adaptive bake cage + 2048 px Cycles OptiX PBR bake + `skin_finish`!
    for eo in gr_eyes.values():
        eo.hide_render = True
    hide.unwrap(cage_0, -10.51 * L)
    bake_cage = shared_pipe._build_bake_cage(cage_0, acc_start_vert, scale_hint=L * 3.6)
    _, maps_lod0 = shared_pipe._bake_body_maps(
        cage_0, [hp_body, hp_acc], bake_cage, "Brontosaurus_CR_Skin", ao_dist=1.05 * L, size=BODY_TEX_LOD0
    )

    for obj in (hp_body, hp_acc, bake_cage):
        bpy.data.objects.remove(obj, do_unlink=True)
    for eo in gr_eyes.values():
        eo.hide_render = False

    # 6. Build clean LOD1..LOD2 (and LOD3 on boss) sharing baked UVs + wet 3D Eyes (`Material #2`)!
    lower_lods = []
    targets = MOUNT_LOD_TRIS if mount_mode else LOWER_LOD_TRIS
    for lod_idx in lod_indices[1:]:
        body_copy = cage_0.copy()
        body_copy.data = cage_0.data.copy()
        body_copy.name = f"{asset_id}_body_lod{lod_idx}"
        bpy.context.collection.objects.link(body_copy)

        if lod_idx >= 2:
            # Strip tiny mouth peg teeth/tongue (`cr_acc_kind in (0, 1, 4)`) before aggressive LOD2/LOD3 DECIMATE
            bm_strip = bmesh.new()
            bm_strip.from_mesh(body_copy.data)
            kl = bm_strip.faces.layers.int.get("cr_acc_kind")
            if kl is not None:
                drop_kinds = (0, 1, 2, 3, 4) if lod_idx >= 3 else (0, 1, 4)
                drop_fs = [f for f in bm_strip.faces if f[kl] in drop_kinds]
                if drop_fs:
                    bmesh.ops.delete(bm_strip, geom=drop_fs, context="FACES")
                    bm_strip.to_mesh(body_copy.data)
                    body_copy.data.update()
            bm_strip.free()

        eye_lod = gr_eyes[lod_idx]
        eye_tris = sum(max(1, len(p_f.vertices) - 2) for p_f in eye_lod.data.polygons)
        target_body_tris = max(240, targets[lod_idx] - eye_tris)
        cur_tris = sum(max(1, len(p_f.vertices) - 2) for p_f in body_copy.data.polygons)
        if cur_tris > target_body_tris:
            mod = body_copy.modifiers.new("Decimate", "DECIMATE")
            mod.ratio = max(0.03, min(1.0, target_body_tris / cur_tris))
            mod.use_collapse_triangulate = True
            bpy.context.view_layer.objects.active = body_copy
            bpy.ops.object.modifier_apply(modifier=mod.name)
        if mount_mode and lod_idx >= 2:
            _cap_distal_tail(body_copy, float(recipe["sections"]["anatomy"]["length_m"]))

        small_maps = _smaller_maps(maps_lod0, BODY_TEX_LOWER[lod_idx], lod_idx)
        body_mat_l = baking.runtime_material(small_maps)
        body_mat_l.name = f"Brontosaurus_CR_Skin_L{lod_idx}"
        body_copy.data.materials.clear()
        body_copy.data.materials.append(body_mat_l)

        eye_lod.data.materials.clear()
        eye_lod.data.materials.append(eye_mats[lod_idx])

        bpy.ops.object.select_all(action="DESELECT")
        body_copy.select_set(True)
        eye_lod.select_set(True)
        bpy.context.view_layer.objects.active = body_copy
        bpy.ops.object.join()
        body_copy.name = f"Brontosaurus_LOD{lod_idx}"
        shared_pipe._triangulate_clean(body_copy)
        _discard_collapsed_shells(body_copy)
        lower_lods.append((lod_idx, body_copy))

    # Join glossy wet 3D Eyes (`Material #2`) onto LOD0 (cap cleanly <= 9800 tris if needed!)
    eye0 = gr_eyes[0]
    eye0_tris = sum(max(1, len(p_f.vertices) - 2) for p_f in eye0.data.polygons)
    cur0_tris = sum(max(1, len(p_f.vertices) - 2) for p_f in cage_0.data.polygons)
    if cur0_tris + eye0_tris > 9800:
        mod0 = cage_0.modifiers.new("Decimate", "DECIMATE")
        mod0.ratio = max(0.5, (9700 - eye0_tris) / max(cur0_tris, 1))
        mod0.use_collapse_triangulate = True
        bpy.context.view_layer.objects.active = cage_0
        bpy.ops.object.modifier_apply(modifier=mod0.name)
    bpy.ops.object.select_all(action="DESELECT")
    cage_0.select_set(True)
    eye0.select_set(True)
    bpy.context.view_layer.objects.active = cage_0
    bpy.ops.object.join()
    cage_0.name = "Brontosaurus_LOD0"
    shared_pipe._triangulate_clean(cage_0)

    lod_entries = [(0, cage_0), *lower_lods]

    # 7. Build exact 40-bone `sauropod_colossal_v1` armature, bind all LODs, attach mount sockets & bake clips!
    root = bpy.data.objects.new("asset_root", None)
    bpy.context.collection.objects.link(root)
    armature = rig_and_weights.create_armature(root, bones)
    for _, obj in lod_entries:
        clean_w = _clean_weights_for_export(shared_pipe._extract_vgroups(obj), family.PARENTS)
        obj.vertex_groups.clear()
        shared_pipe._attach_vgroups(obj, clean_w)
        obj.parent = armature
        modifier = obj.modifiers.new("Brontosaurus skin", "ARMATURE")
        modifier.object = armature
        common.finalize_game_mesh(obj)

    if mount_mode:
        rig_and_weights.attach_sockets(armature, lod_entries[0][1], landmarks, seat_lift=0.055)

    motion.bake_all(armature, landmarks, mount_mode=mount_mode)
    if asset_id == "ancestral_brontosaurus":
        contacts.publish(asset_id, out_dir)

    bpy.ops.outliner.orphans_purge(do_local_ids=True, do_linked_ids=True, do_recursive=True)
    if asset_id == "ancestral_brontosaurus":
        bpy.ops.wm.save_as_mainfile(
            filepath=str(source_dir / "brontosaurus_canonical_gameready.blend"), compress=True
        )
        if out_dir is not None:
            titan_variants.export(asset_id, lod_entries, out_dir)

    if out_dir is not None:
        return common.export_lod_series(lod_entries, out_dir)
    return {}
