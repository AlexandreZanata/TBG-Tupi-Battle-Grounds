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
from mathutils import Vector

from .. import common, contacts, titan_variants
from .. import titan_hide as hide
from . import (
    anatomy,
    topology,
    sculpt_detail,
    accessories,
    shading,
    rig_and_weights,
    motion,
)

TEX_SPECS = {
    0: (1024, 512, 256),
    1: (512, 256, 128),
    2: (256, 128, 64),
    3: (128, 64, 32),
}


def build(recipe, out_dir=None):
    """Build Brontosaurus excelsus high-poly, canonical game-ready blends, and LOD0..LOD3 GLBs."""
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.context.preferences.filepaths.save_version = 0
    scene = bpy.context.scene
    scene.unit_settings.system = "METRIC"
    scene.unit_settings.scale_length = 1.0
    scene.render.fps = 30

    asset_id = recipe["id"]
    int(recipe["seed"])
    appearance = recipe["sections"]["appearance"]
    landmarks = anatomy.reference_landmarks(recipe)
    bones = landmarks["bones"]
    p = landmarks["params"]

    repo_root = Path(__file__).resolve().parents[5]
    source_dir = repo_root / "asset_source" / "creature_realism" / "brontosaurus"
    source_dir.mkdir(parents=True, exist_ok=True)

    # 1. Build LOD0 cage + Catmull-Clark Level-2 silhouette target + Level-3 detailed High-Poly Sculpt
    cage_0 = topology.build_cage(landmarks, lod=0, name="Brontosaurus_LOD0_Cage")
    hp_l2, min_z_l2 = sculpt_detail.sculpt_highpoly(
        cage_0,
        landmarks,
        recipe,
        subsurf_levels=2,
        include_tertiary=False,
        name="Brontosaurus_HP_L2",
    )
    hp_body, min_z_hp = sculpt_detail.sculpt_highpoly(
        cage_0,
        landmarks,
        recipe,
        subsurf_levels=3,
        include_tertiary=True,
        name="Brontosaurus_HighPoly_Body",
    )

    # Ground cages & hp_l2 cleanly to exact `min_z = 0` matching `hp_body`
    for v in cage_0.data.vertices:
        v.co.z -= min_z_hp
    cage_0.data.update()
    for v in hp_l2.data.vertices:
        v.co.z += min_z_l2 - min_z_hp
    hp_l2.data.update()

    # Build closed-manifold accessories & wet 3D eyes on HP & LODs, shifted by exact `-min_z_hp`
    hp_acc, acc_bone_names = accessories.build_keratin_and_tongue(
        landmarks, lod=0, name="Brontosaurus_HighPoly_Acc"
    )
    hp_eyes = accessories.build_eyeballs(
        landmarks, lod=0, name="Brontosaurus_HighPoly_Eyes"
    )

    shift_z = Vector((0.0, 0.0, -min_z_hp))
    for obj in (hp_acc, hp_eyes):
        for v in obj.data.vertices:
            v.co.z -= min_z_hp
        obj.data.update()

    bones = {
        k: (
            v[0] if k == "root" else v[0] + shift_z,
            v[1] if k == "root" else v[1] + shift_z,
        )
        for k, v in bones.items()
    }
    for k, val in list(landmarks.items()):
        if isinstance(val, Vector):
            landmarks[k] = val + shift_z
    landmarks["bones"] = bones

    # 2. Apply semantic vertex colors & multi-zone Cycles shaders onto High-Poly source
    hp_skin_mat = hide.skin(appearance, sauropod=True, seed=recipe["seed"])
    hard_materials = (
        hide.material("Dentin", (0.44, 0.38, 0.23), 0.46),
        hide.material("Adoral tissue", (0.16, 0.065, 0.043), 0.52),
        hide.material("Keratin", (0.080, 0.058, 0.039), 0.70),
        hp_skin_mat,
        hide.material("Naris", (0.020, 0.015, 0.012), 0.62),
    )

    def assign_accessories(obj):
        for material in hard_materials:
            obj.data.materials.append(material)
        kinds = obj.data.attributes["cr_acc_kind"].data
        for poly in obj.data.polygons:
            poly.material_index = kinds[poly.index].value

    eye_lod0_mat = shading.build_eye_runtime_material(appearance, px=TEX_SPECS[0][2])

    hp_body.data.materials.append(hp_skin_mat)
    assign_accessories(hp_acc)
    hp_eyes.data.materials.append(eye_lod0_mat)

    # Save canonical editable High-Poly .blend once per base creature (or per variant)
    hp_l2.hide_render = True
    cage_0.hide_render = True
    if asset_id == "ancestral_brontosaurus":
        bpy.ops.wm.save_as_mainfile(
            filepath=str(source_dir / "brontosaurus_highpoly.blend"), compress=True
        )
    hp_l2.hide_render = True
    cage_0.hide_render = False

    # 3. Build LOD0..LOD3 Game-Ready body + accessories + eyes cleanly and bake PBR maps
    lod_entries = []
    hp_body.hide_render = hp_acc.hide_render = True
    hp_eyes.hide_render = True

    for lod in (0, 1, 2, 3):
        tex_px, orm_px, eye_px = TEX_SPECS[lod]
        cage = (
            cage_0
            if lod == 0
            else topology.build_cage(
                landmarks, lod=lod, name=f"Brontosaurus_LOD{lod}_Cage"
            )
        )
        if lod > 0:
            for v in cage.data.vertices:
                v.co.z -= min_z_hp
            cage.data.update()

        common.project_cage_to_highpoly(
            cage, hp_l2, anatomy.PROTECTED_SHRINK_REGIONS, protect_weight=0.18
        )

        # Compute semantic body weights before joining accessories & eyes
        body_weights = rig_and_weights.compute_body_weights(cage, bones, p)

        acc_lod, acc_bnames = accessories.build_keratin_and_tongue(
            landmarks, lod=lod, name=f"Acc_LOD{lod}"
        )
        acc_weights = [
            [(acc_bnames[item.value], 1.0)]
            for item in acc_lod.data.attributes["cr_bone_id"].data
        ]
        eyes_lod = accessories.build_eyeballs(landmarks, lod=lod, name=f"Eyes_LOD{lod}")
        eye_weights = [
            [("eye_l" if item.value == 0 else "eye_r", 1.0)]
            for item in eyes_lod.data.attributes["cr_bone_id"].data
        ]
        # Blender may reorder vertices during joins and triangulation. Attach each
        # weight to its own shell now so mesh operations carry the deform layer.
        for shell, rows in (
            (cage, body_weights),
            (acc_lod, acc_weights),
            (eyes_lod, eye_weights),
        ):
            names = sorted({name for row in rows for name, _ in row})
            groups = {name: shell.vertex_groups.new(name=name) for name in names}
            for index, row in enumerate(rows):
                for name, weight in row:
                    groups[name].add([index], weight, "REPLACE")

        cage.data.materials.append(hp_skin_mat)
        assign_accessories(acc_lod)
        bpy.ops.object.select_all(action="DESELECT")
        cage.select_set(True)
        if len(acc_lod.data.vertices) > 0:
            acc_lod.select_set(True)
        else:
            bpy.data.objects.remove(acc_lod, do_unlink=True)
        bpy.context.view_layer.objects.active = cage
        bpy.ops.object.join()
        cage.name = f"brontosaurus_body_lod{lod}"

        # Hide other objects from Cycles bake while baking this LOD directly from HP source
        eyes_lod.hide_render = True
        hide.unwrap(cage, -10.51 * p["L"])
        height_path = source_dir / f"{asset_id}_height.png" if lod == 0 else None
        body_mat = hide.bake(cage, tex_px, height_path, "Brontosaurus")
        cage.data.materials.clear()
        cage.data.materials.append(body_mat)
        for poly in cage.data.polygons:
            poly.material_index = 0
        eye_mat = (
            eye_lod0_mat
            if lod == 0
            else shading.build_eye_runtime_material(appearance, px=eye_px)
        )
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
        cage.hide_render = True
        lod_entries.append((lod, cage))

    # 4. Remove High-Poly objects from runtime scene before rigging/animation export
    for obj in (hp_body, hp_acc, hp_eyes, hp_l2):
        bpy.data.objects.remove(obj, do_unlink=True)

    # 5. Build exact 39-bone `sauropod_colossal_v1` armature, bind all 4 LODs, author & bake 18 clips!
    root = bpy.data.objects.new("asset_root", None)
    bpy.context.collection.objects.link(root)
    armature = rig_and_weights.create_armature(root, bones)
    for _, cage in lod_entries:
        cage.parent = armature
        modifier = cage.modifiers.new("Brontosaurus skin", "ARMATURE")
        modifier.object = armature
        cage.hide_render = False
    motion.bake_all(armature, landmarks)
    contacts.publish(asset_id, out_dir)
    bpy.ops.outliner.orphans_purge(
        do_local_ids=True, do_linked_ids=True, do_recursive=True
    )

    if asset_id == "ancestral_brontosaurus":
        bpy.ops.wm.save_as_mainfile(
            filepath=str(source_dir / "brontosaurus_canonical_gameready.blend"),
            compress=True,
        )

    export_list = lod_entries
    if out_dir is not None:
        titan_variants.export(asset_id, export_list, out_dir)
        return common.export_lod_series(export_list, out_dir)
    return {}
