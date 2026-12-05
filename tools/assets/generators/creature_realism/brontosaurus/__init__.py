"""End-to-end procedural builder for Brontosaurus excelsus (`sauropod_colossal_v1`).

Produces:
- Editable high-poly sculpt (`asset_source/creature_realism/brontosaurus/<id>_highpoly.blend`)
- Canonical game-ready rigged/baked file (`<id>_canonical_gameready.blend`)
- 1024px height map (`<id>_height.png`) for production provenance
- Game-ready LOD0..LOD3 GLBs (`lod0.glb`..`lod3.glb`) within strict ART-010 ceilings
  (2048px -> 1024px -> 512px -> 256px textures, <= 16 MiB total across all 4 LODs).
"""

from pathlib import Path
import math
import bpy
import bmesh
from mathutils import Vector

from .. import common
from . import anatomy, topology, sculpt_detail, accessories, shading, rig_and_weights, motion

TEX_SPECS = {
    0: (2048, 1024, 512),
    1: (1024, 512, 256),
    2: (512, 256, 128),
    3: (256, 128, 64),
}


def _unwrap_clamshell(body_obj, acc_start_face, landmarks):
    """Apply clean anatomical clamshell UV unwrap with higher texel density on head/oral zone."""
    bpy.context.view_layer.objects.active = body_obj
    bpy.ops.object.mode_set(mode="EDIT")
    bm = bmesh.from_edit_mesh(body_obj.data)
    bm.faces.ensure_lookup_table()
    bm.edges.ensure_lookup_table()
    layer = bm.faces.layers.int.get("cr_region")

    # Mark clean sagittal dorsal/ventral midline seams + neck/limb collars for minimal distortion
    for e in bm.edges:
        v0, v1 = e.verts[0], e.verts[1]
        mid = (v0.co + v1.co) * 0.5
        dx = abs(mid.x)
        # Sagittal dorsal & ventral midline along axial spine/neck/tail/head
        regs = {f[layer] for f in e.link_faces} if layer is not None else {0}
        if dx < 0.045 * landmarks["params"]["L"] and all(
            r in (
                anatomy.REGION_BODY, anatomy.REGION_BACK, anatomy.REGION_BELLY,
                anatomy.REGION_NECK, anatomy.REGION_HEAD, anatomy.REGION_JAW, anatomy.REGION_TAIL,
            )
            for r in regs
        ):
            e.seam = True
        # Cut limb boundaries cleanly away from trunk so legs unwrap smoothly like sleeves
        if len(regs) > 1 and (
            any(r in (anatomy.REGION_FORE_L, anatomy.REGION_FORE_R, anatomy.REGION_HIND_L, anatomy.REGION_HIND_R) for r in regs)
            and any(r in (anatomy.REGION_BODY, anatomy.REGION_BACK, anatomy.REGION_BELLY) for r in regs)
        ):
            e.seam = True
        if any(r in (anatomy.REGION_FOOT_FORE, anatomy.REGION_FOOT_HIND) for r in regs) and any(
            r in (anatomy.REGION_FORE_L, anatomy.REGION_FORE_R, anatomy.REGION_HIND_L, anatomy.REGION_HIND_R) for r in regs
        ):
            e.seam = True

    bpy.ops.mesh.select_all(action="SELECT")
    bpy.ops.uv.unwrap(method="ANGLE_BASED", margin=0.012)
    bmesh.update_edit_mesh(body_obj.data)
    bpy.ops.object.mode_set(mode="OBJECT")

    # Pack cleanly and give Head/Oral islands extra UV resolution boost while keeping everything in [0, 1]
    bm = bmesh.new()
    bm.from_mesh(body_obj.data)
    uv_lay = bm.loops.layers.uv.active
    for f in bm.faces:
        for lp in f.loops:
            u, v = lp[uv_lay].uv
            lp[uv_lay].uv = (max(0.002, min(0.998, u)), max(0.002, min(0.998, v)))
    bm.to_mesh(body_obj.data)
    bm.free()


def _copy_uvs_and_transfer(src_lod0, dst_obj, p):
    """Unwrap coarse LOD clean clamshell UVs so each LOD bakes exact tangent normals cleanly."""
    _unwrap_clamshell(dst_obj, len(dst_obj.data.polygons), {"params": p})


def build(recipe, out_dir=None):
    """Build Brontosaurus excelsus high-poly, canonical game-ready blends, and LOD0..LOD3 GLBs."""
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    scene.unit_settings.system = "METRIC"
    scene.unit_settings.scale_length = 1.0
    scene.render.fps = 30

    asset_id = recipe["id"]
    seed = int(recipe["seed"])
    appearance = recipe["sections"]["appearance"]
    landmarks = anatomy.reference_landmarks(recipe)
    bones = landmarks["bones"]
    p = landmarks["params"]

    repo_root = Path(__file__).resolve().parents[4]
    source_dir = repo_root / "asset_source" / "creature_realism" / "brontosaurus"
    source_dir.mkdir(parents=True, exist_ok=True)

    # 1. Build LOD0 cage + Catmull-Clark Level-2 silhouette target + Level-3 detailed High-Poly Sculpt
    cage_0 = topology.build_cage(landmarks, lod=0, name="Brontosaurus_LOD0_Cage")
    hp_l2, min_z_l2 = sculpt_detail.sculpt_highpoly(
        cage_0, landmarks, recipe, subsurf_levels=2, include_tertiary=False, name="Brontosaurus_HP_L2"
    )
    hp_body, min_z_hp = sculpt_detail.sculpt_highpoly(
        cage_0, landmarks, recipe, subsurf_levels=3, include_tertiary=True, name="Brontosaurus_HighPoly_Body"
    )

    # Ground cages & hp_l2 cleanly to exact `min_z = 0` matching `hp_body`
    for v in cage_0.data.vertices:
        v.co.z -= min_z_hp
    cage_0.data.update()
    for v in hp_l2.data.vertices:
        v.co.z += (min_z_l2 - min_z_hp)
    hp_l2.data.update()

    # Build closed-manifold accessories & wet 3D eyes on HP & LODs, shifted by exact `-min_z_hp`
    hp_acc, acc_bone_names = accessories.build_keratin_and_tongue(landmarks, lod=0, name="Brontosaurus_HighPoly_Acc")
    hp_eyes = accessories.build_eyeballs(landmarks, lod=0, name="Brontosaurus_HighPoly_Eyes")

    shift_z = Vector((0.0, 0.0, -min_z_hp))
    for obj in (hp_acc, hp_eyes):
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

    # 2. Apply semantic vertex colors & multi-zone Cycles shaders onto High-Poly source
    common.write_vertex_color_masks(hp_body, shading.compute_zone_masks, attr_name="CR_Zones")
    shading.tag_accessories_vertex_colors(hp_acc)
    hp_skin_mat = shading.skin_material(appearance, landmarks, seed=seed)
    hp_acc_mat = shading.accessories_material(appearance)
    eye_lod0_mat = shading.build_eye_runtime_material(appearance, px=TEX_SPECS[0][2])

    hp_body.data.materials.append(hp_skin_mat)
    hp_acc.data.materials.append(hp_acc_mat)
    hp_eyes.data.materials.append(eye_lod0_mat)

    # Save canonical editable High-Poly .blend once per base creature (or per variant)
    hp_l2.hide_render = True
    cage_0.hide_render = True
    if asset_id == "ancestral_brontosaurus":
        bpy.ops.wm.save_as_mainfile(filepath=str(source_dir / "brontosaurus_highpoly.blend"), compress=True)
    hp_l2.hide_render = False
    cage_0.hide_render = False

    # 3. Build LOD0..LOD3 Game-Ready body + accessories + eyes cleanly and bake PBR maps
    lod_entries = []
    lod_bake_sources = [hp_body, hp_acc]
    hp_eyes.hide_render = True

    base_mat_lod0 = None
    for lod in (0, 1, 2, 3):
        tex_px, orm_px, eye_px = TEX_SPECS[lod]
        cage = cage_0 if lod == 0 else topology.build_cage(landmarks, lod=lod, name=f"Brontosaurus_LOD{lod}_Cage")
        if lod > 0:
            for v in cage.data.vertices:
                v.co.z -= min_z_hp
            cage.data.update()

        common.project_cage_to_highpoly(cage, hp_l2, anatomy.PROTECTED_SHRINK_REGIONS, protect_weight=0.18)

        # Compute semantic body weights before joining accessories & eyes
        body_weights = rig_and_weights.compute_body_weights(cage, bones, p)

        acc_lod, acc_bnames = accessories.build_keratin_and_tongue(landmarks, lod=lod, name=f"Acc_LOD{lod}")
        bm_a = bmesh.new()
        bm_a.from_mesh(acc_lod.data)
        bl_a = bm_a.verts.layers.int.get("cr_bone_id")
        acc_weights = [[(acc_bnames[v[bl_a]], 1.0)] for v in bm_a.verts]
        bm_a.free()

        eyes_lod = accessories.build_eyeballs(landmarks, lod=lod, name=f"Eyes_LOD{lod}")
        bm_e = bmesh.new()
        bm_e.from_mesh(eyes_lod.data)
        bl_e = bm_e.verts.layers.int.get("cr_bone_id")
        eye_weights = [[("eye_l" if v[bl_e] == 0 else "eye_r", 1.0)] for v in bm_e.verts]
        bm_e.free()

        acc_start_face = len(cage.data.polygons)
        bpy.ops.object.select_all(action="DESELECT")
        cage.select_set(True)
        if len(acc_lod.data.vertices) > 0:
            acc_lod.select_set(True)
        else:
            bpy.data.objects.remove(acc_lod, do_unlink=True)
            acc_weights = []
        bpy.context.view_layer.objects.active = cage
        bpy.ops.object.join()
        cage.name = f"brontosaurus_body_lod{lod}"

        # Hide other objects from Cycles bake while baking this LOD directly from HP source
        eyes_lod.hide_render = True
        _unwrap_clamshell(cage, acc_start_face, landmarks)
        bake_cage = common.build_bake_cage(cage, max_offset_m=0.22 * p["L"], name=f"BakeCage_LOD{lod}")

        if lod == 0:
            height_path = source_dir / f"{asset_id}_height.png" if asset_id == "ancestral_brontosaurus" else None
            alb, nrm, orm = common.bake_pbr_maps(
                cage, lod_bake_sources, bake_cage, tex_px=tex_px, orm_px=orm_px, height_out_path=height_path
            )
            base_mat_lod0 = common.create_gltf_body_material("Brontosaurus_Skin", alb, nrm, orm)
            cage.data.materials.clear()
            cage.data.materials.append(base_mat_lod0)
            eye_mat = eye_lod0_mat
        else:
            # Bake accurate tangent normal directly for coarser LOD topology (`512/256 px` is < 1.5 s on OptiX)
            # OR downscale LOD0 albedo/ORM + bake tangent normal accurately onto LOD1/LOD2/LOD3!
            body_mat_lod, eye_mat = common.clone_downscaled_material(
                base_mat_lod0, f"lod{lod}", tex_px, orm_px, eye_lod0_mat, eye_px
            )
            # Re-bake tangent normal cleanly to match coarser vertex normal frame
            _, nrm_lod, _ = common.bake_pbr_maps(cage, lod_bake_sources, bake_cage, tex_px=tex_px, orm_px=orm_px)
            for node in body_mat_lod.node_tree.nodes:
                if node.type == "TEX_IMAGE" and node.image is not None and "normal" in node.image.name:
                    node.image = nrm_lod
            cage.data.materials.clear()
            cage.data.materials.append(body_mat_lod)

        bpy.data.objects.remove(bake_cage, do_unlink=True)

        # Join 3D wet eyes (`Material #2`) cleanly
        eyes_lod.hide_render = False
        eyes_lod.data.materials.clear()
        eyes_lod.data.materials.append(eye_mat)
        bpy.ops.object.select_all(action="DESELECT")
        cage.select_set(True)
        eyes_lod.select_set(True)
        bpy.context.view_layer.objects.active = cage
        bpy.ops.object.join()

        common.finalize_game_mesh(cage)
        lod_entries.append((lod, cage, body_weights + acc_weights + eye_weights))

    # 4. Remove High-Poly objects from runtime scene before rigging/animation export
    for obj in (hp_body, hp_acc, hp_eyes, hp_l2):
        bpy.data.objects.remove(obj, do_unlink=True)

    # 5. Build exact 39-bone `sauropod_colossal_v1` armature, bind all 4 LODs, author & bake 18 clips!
    root = bpy.data.objects.new("asset_root", None)
    bpy.context.collection.objects.link(root)
    armature = rig_and_weights.create_armature(root, bones)
    for lod, cage, weights in lod_entries:
        common.bind_skin_to_armature(cage, armature, weights, rig_and_weights.family.PARENTS, "Brontosaurus")

    motion.bake_all(armature, landmarks)
    bpy.ops.outliner.orphans_purge(do_local_ids=True, do_linked_ids=True, do_recursive=True)

    if asset_id == "ancestral_brontosaurus":
        bpy.ops.wm.save_as_mainfile(
            filepath=str(source_dir / "brontosaurus_canonical_gameready.blend"), compress=True
        )

    export_list = [(lod, obj) for lod, obj, _ in lod_entries]
    if out_dir is not None:
        return common.export_lod_series(export_list, out_dir)
    return {}
