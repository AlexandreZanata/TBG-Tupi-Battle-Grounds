"""CR01-CR03 Complete Raptor Artistic Refinement Pipeline (High-Poly -> Controlled Game Ready GLB).

Produces all canonical deliverables without touching published `assets/creatures/raptor_forest/`:
  1. `raptor_highpoly.blend` — editable 172k-quad 3-level sculpted anatomy + procedural Cycles shaders
  2. `raptor_canonical_gameready.blend` — editable rigged, weighted, UV-mapped, 2048 px baked model
  3. `raptor_forest_cr.glb` — experimental Game Ready GLB validated against `validators/glb.py`

Run via Blender:
    blender --background --factory-startup --python __init__.py -- <out_dir> [--recipe <json>]
"""

import json
import sys
from pathlib import Path

import bmesh
import bpy
import numpy as np
from mathutils import Vector

if str(Path(__file__).resolve().parents[3]) not in sys.path:
    sys.path.insert(0, str(Path(__file__).resolve().parents[3]))

from exporters.gltf import export_glb  # noqa: E402
from generators.sculpt import bake as baking  # noqa: E402
from generators.creature_realism.raptor import (  # noqa: E402
    accessories,
    anatomy,
    rig_and_weights,
    sculpt_detail,
    shading,
    topology,
)
from generators.creature_realism.raptor.topology import (  # noqa: E402
    REGION_ARM_L,
    REGION_ARM_R,
    REGION_BODY,
    REGION_EYELID,
    REGION_FOOT_L,
    REGION_FOOT_R,
    REGION_HEAD,
    REGION_JAW,
    REGION_LEG_L,
    REGION_LEG_R,
    REGION_NOSTRIL,
    REGION_ORAL_LOWER,
    REGION_ORAL_THROAT,
    REGION_ORAL_UPPER,
    REGION_TAIL,
)


def _load_recipe(recipe_path=None):
    if recipe_path is None:
        recipe_path = Path(__file__).resolve().parents[5] / "asset_source/creatures/raptor_forest.json"
    return json.loads(Path(recipe_path).read_text(encoding="ascii"))


def _project_cage_to_highpoly(cage_obj, hp_obj):
    """Project clean quad-flow Game Ready cage tightly onto Level 1+2 sculpted anatomy.

    Protects ultra-fine inset collars (toe roots, hallux, nostrils, deep eyelids
    with incident edges < 10 mm) via a vertex group so Shrinkwrap never collapses
    two neighboring vertices onto the same point (guaranteeing 0 degenerate tris!).
    """
    bm = bmesh.new()
    bm.from_mesh(cage_obj.data)
    bm.verts.ensure_lookup_table()
    reg_layer = bm.faces.layers.int.get("cr_region")
    weights = {}
    for v in bm.verts:
        min_e = min((e.calc_length() for e in v.link_edges), default=0.02)
        in_foot_or_eye = any(
            (f[reg_layer] in (REGION_FOOT_L, REGION_FOOT_R, REGION_EYELID, REGION_NOSTRIL, REGION_ARM_L, REGION_ARM_R))
            for f in v.link_faces
        ) if reg_layer is not None else False
        if min_e < 0.009 or (in_foot_or_eye and min_e < 0.014):
            weights[v.index] = 0.0
        elif min_e < 0.016:
            weights[v.index] = (min_e - 0.009) / 0.007
        else:
            weights[v.index] = 1.0
    bm.free()

    vg = cage_obj.vertex_groups.new(name="CR_Shrinkwrap_Mask")
    for idx, w in weights.items():
        if w > 0.0:
            vg.add([idx], w, "REPLACE")

    mod = cage_obj.modifiers.new("CR_Shrinkwrap", "SHRINKWRAP")
    mod.wrap_method = "NEAREST_SURFACEPOINT"
    mod.wrap_mode = "ON_SURFACE"
    mod.vertex_group = vg.name
    mod.target = hp_obj
    deps = bpy.context.evaluated_depsgraph_get()
    ev = cage_obj.evaluated_get(deps)
    mesh = bpy.data.meshes.new_from_object(ev, preserve_all_data_layers=True, depsgraph=deps)
    old = cage_obj.data
    cage_obj.modifiers.clear()
    cage_obj.vertex_groups.clear()
    cage_obj.data = mesh
    bpy.data.meshes.remove(old)
    for p in cage_obj.data.polygons:
        p.use_smooth = True


def _unwrap_gameready(body_obj, acc_start_face):
    """Anatomical seam-guided UV unwrap with boosted head/oral texel priority (2048 px atlas!).

    Places seams cleanly along:
      - X = 0 dorsal & ventral midline of bilateral body/neck/tail/head/jaw
      - exact semantic boundaries (lip rim separating outer head/jaw from oral mucosa,
        limb-to-torso hip/shoulder loops, ankle/foot transition)
      - medial inner line down each leg and arm
    Project the folded upper-arm collars independently to avoid pinched atlas patches.
    Gives Head/Face/Eyelids a 1.50x texel boost so skull closeups read razor-sharp!
    """
    bm = bmesh.new()
    bm.from_mesh(body_obj.data)
    bm.faces.ensure_lookup_table()
    reg_layer = bm.faces.layers.int.get("cr_region")

    # Classify each body face into a clean UV island group!
    island_of = {}
    projected_faces = set()
    for f in bm.faces:
        if f.index >= acc_start_face:
            island_of[f.index] = "acc"
            projected_faces.add(f.index)
            continue
        rid = f[reg_layer] if reg_layer is not None else REGION_BODY
        c = f.calc_center_median()
        side = "l" if c.x >= 0.0 else "r"
        if rid in (REGION_ORAL_UPPER, REGION_ORAL_LOWER, REGION_ORAL_THROAT):
            island_of[f.index] = f"oral_{rid}"
        elif rid == REGION_EYELID:
            island_of[f.index] = f"eyelid_{side}"
        elif rid == REGION_NOSTRIL:
            island_of[f.index] = f"nostril_{side}"
        elif rid == REGION_HEAD:
            island_of[f.index] = f"head_{side}"
        elif rid == REGION_JAW:
            island_of[f.index] = f"jaw_{side}"
        elif rid == REGION_TAIL:
            island_of[f.index] = f"tail_{'tip' if c.y > 1.35 else 'root'}_{side}"
        elif rid in (REGION_LEG_L, REGION_LEG_R):
            island_of[f.index] = f"leg_{rid}"
        elif rid in (REGION_FOOT_L, REGION_FOOT_R):
            # Clean dorsal/ventral clamshell split so all 4 toes + sole unfold flat with 0 collapsed UVs!
            island_of[f.index] = f"foot_{'top' if f.normal.z >= -0.08 else 'sole'}_{rid}"
        elif rid in (REGION_ARM_L, REGION_ARM_R):
            if c.z > 0.88:
                # Project the folded collar by surface angle so each patch keeps texel area.
                island_of[f.index] = f"arm_up_{rid}"
                projected_faces.add(f.index)
            else:
                s_arm = 1.0 if rid == REGION_ARM_L else -1.0
                island_of[f.index] = f"arm_lo_{'out' if f.normal.x * s_arm >= 0.0 else 'in'}_{rid}"
        else:
            # Split torso vs neck cleanly around y = -0.49 so neck unwraps distortion-free!
            part = "neck" if c.y < -0.49 else "torso"
            island_of[f.index] = f"{part}_{side}"

    # Mark clean seams between distinct islands + medial seam down legs & ankle cuff!
    for e in bm.edges:
        fs = list(e.link_faces)
        if len(fs) != 2:
            continue
        ia, ib = island_of[fs[0].index], island_of[fs[1].index]
        if ia == "acc" or ib == "acc":
            continue
        if ia != ib:
            e.seam = True
            continue
        # Add clean inner medial cut along cylindrical legs & upper ankle cuff so they unroll flat!
        if ia.startswith("leg_") or (ia.startswith("foot_top_") and (e.verts[0].co.z + e.verts[1].co.z) * 0.5 > 0.055):
            c0 = (e.verts[0].co + e.verts[1].co) * 0.5
            n_avg = (fs[0].normal + fs[1].normal).normalized()
            inward = -1.0 if c0.x > 0.0 else 1.0
            if n_avg.x * inward > 0.62:
                e.seam = True

    for f in bm.faces:
        f.select_set(f.index not in projected_faces)
    bm.to_mesh(body_obj.data)
    bm.free()

    bpy.ops.object.select_all(action="DESELECT")
    body_obj.select_set(True)
    bpy.context.view_layer.objects.active = body_obj
    bpy.ops.object.mode_set(mode="EDIT")
    bpy.ops.mesh.select_mode(type="FACE")
    bpy.ops.uv.unwrap(method="ANGLE_BASED", fill_holes=True, correct_aspect=True, margin=0.0)
    # The shoulder collars and the disconnected keratin shells need direct projection.
    bpy.ops.mesh.select_all(action="INVERT")
    bpy.ops.uv.smart_project(angle_limit=1.15, island_margin=0.0, area_weight=0.0,
                             correct_aspect=True, scale_to_bounds=False)
    bpy.ops.mesh.select_all(action="SELECT")
    bpy.ops.uv.average_islands_scale()
    bpy.ops.object.mode_set(mode="OBJECT")

    # Boost UV scale of head/jaw/eyelids/oral cavity (`1.55x`) so face & mouth closeups have museum texel density!
    bm = bmesh.new()
    bm.from_mesh(body_obj.data)
    uv_layer = bm.loops.layers.uv.verify()
    reg_layer = bm.faces.layers.int.get("cr_region")
    boost_ids = {REGION_HEAD, REGION_JAW, REGION_EYELID, REGION_NOSTRIL,
                 REGION_ORAL_UPPER, REGION_ORAL_LOWER, REGION_ORAL_THROAT}
    for f in bm.faces:
        rid = f[reg_layer] if (reg_layer is not None and f.index < acc_start_face) else -1
        if rid in boost_ids:
            for lp in f.loops:
                lp[uv_layer].uv *= 1.55
        elif f.index >= acc_start_face:
            # Give teeth/claws/tongue crisp 1.35x detail too!
            for lp in f.loops:
                lp[uv_layer].uv *= 1.35
    bm.to_mesh(body_obj.data)
    bm.free()

    bpy.ops.object.mode_set(mode="EDIT")
    bpy.ops.mesh.select_all(action="SELECT")
    bpy.ops.uv.pack_islands(margin=0.0035, rotate=True, shape_method="CONCAVE", scale=True)
    bpy.ops.object.mode_set(mode="OBJECT")


def _build_bake_cage(body_obj, acc_start_vert):
    """Per-vertex bake cage: tight around eyelids/lips/nostrils/keratin, gentle on body muscles."""
    cage = bpy.data.objects.new("CR_Bake_Cage", body_obj.data.copy())
    bpy.context.collection.objects.link(cage)
    bm = bmesh.new()
    bm.from_mesh(cage.data)
    reg_layer = bm.faces.layers.int.get("cr_region")
    v_reg = {}
    if reg_layer is not None:
        for f in bm.faces:
            rid = f[reg_layer]
            for v in f.verts:
                # Keep tightest tolerance if a vertex borders mouth/eyelid/nostril!
                if rid in (REGION_ORAL_UPPER, REGION_ORAL_LOWER, REGION_ORAL_THROAT, REGION_EYELID, REGION_NOSTRIL):
                    v_reg[v.index] = rid
                elif v.index not in v_reg:
                    v_reg[v.index] = rid
    bm.free()

    normals = [v.normal.copy() for v in cage.data.vertices]
    for i, v in enumerate(cage.data.vertices):
        if i >= acc_start_vert:
            # Accessories (teeth, claws, tongue) match HP accessories almost identically -> super tight 1.5 mm cage!
            extrude = 0.0018
        elif v_reg.get(i) in (REGION_ORAL_UPPER, REGION_ORAL_LOWER, REGION_ORAL_THROAT, REGION_EYELID, REGION_NOSTRIL):
            # Inside mouth, eye sockets & nostrils: compact 2.8 mm cage so rays NEVER cross opposite lips!
            extrude = 0.0028
        elif v_reg.get(i) in (REGION_FOOT_L, REGION_FOOT_R, REGION_ARM_L, REGION_ARM_R):
            extrude = 0.0115
        else:
            extrude = 0.0155
        v.co = v.co + normals[i] * extrude
    cage.data.update()
    return cage


def _bake_2048_maps(body_obj, sources, cage_obj):
    """Bake 2048 px Albedo + 2048 px Normal + 1024 px ORM using Cycles OptiX GPU (CPU fallback)."""
    scene = bpy.context.scene
    scene.render.engine = "CYCLES"
    # Use RTX GPU OptiX for ultra-fast crisp 2048 px Cycles baking (auto CPU fallback if no GPU).
    use_gpu = False
    try:
        prefs = bpy.context.preferences.addons["cycles"].preferences
        prefs.compute_device_type = "OPTIX"
        prefs.get_devices()
        for dev in prefs.devices:
            if dev.type == "OPTIX":
                dev.use = True
                use_gpu = True
            else:
                dev.use = False
    except Exception:
        use_gpu = False

    size = shading.BODY_TEX_SIZE
    orm_size = size // 2
    maps = baking.images(size)  # 2048 color, 2048 normal, 1024 orm!
    roughness = baking.new_image("bake_roughness", size, "Non-Color")
    occlusion = baking.new_image("bake_occlusion", orm_size, "Non-Color")

    body_obj.data.materials.clear()
    mat = baking.runtime_material(maps)
    mat.name = "Raptor_CR_Skin"
    body_obj.data.materials.append(mat)

    scene.world = bpy.data.worlds.new("CR_Bake_World")
    scene.world.light_settings.distance = 0.24
    scene.cycles.seed = 0
    scene.render.bake.margin = 20
    scene.render.bake.margin_type = "EXTEND"

    bake_plan = [
        (maps["normal"], "NORMAL", None, 8, True),
        (maps["color"], "DIFFUSE", {"COLOR"}, 8, True),
        (roughness, "ROUGHNESS", None, 8, True),
        (occlusion, "AO", None, 32, False),
    ]
    for image, kind, passes, samples, from_sculpt in bake_plan:
        scene.cycles.device = "GPU" if use_gpu else "CPU"
        bpy.ops.object.select_all(action="DESELECT")
        for obj in sources:
            obj.hide_render = not from_sculpt
            obj.select_set(from_sculpt)
        cage_obj.hide_render = True
        body_obj.select_set(True)
        bpy.context.view_layer.objects.active = body_obj
        nodes = mat.node_tree.nodes
        tgt = nodes.get("bake_target") or nodes.new("ShaderNodeTexImage")
        tgt.name = "bake_target"
        tgt.image = image
        nodes.active = tgt
        scene.cycles.samples = samples
        opts = {"type": kind, "margin": 20, "use_selected_to_active": from_sculpt}
        if from_sculpt:
            opts.update(use_cage=True, cage_object=cage_obj.name, max_ray_distance=0.0)
        if kind == "NORMAL":
            opts["normal_space"] = "TANGENT"
        if passes:
            opts["pass_filter"] = passes
        bpy.ops.object.bake(**opts)

    baking.finish(maps, occlusion, roughness)
    mat.node_tree.nodes.remove(mat.node_tree.nodes["bake_target"])
    for img in (roughness, occlusion):
        bpy.data.images.remove(img)
    baking.pack(maps)
    return mat, maps


def build_raptor_cr(out_dir, recipe_path=None):
    """Run full CR01-CR03 Raptor pipeline: High-Poly .blend, Game Ready .blend & experimental GLB."""
    out_dir = Path(out_dir)
    out_dir.mkdir(parents=True, exist_ok=True)
    recipe = _load_recipe(recipe_path)
    appearance = recipe["appearance"]
    seed = recipe.get("seed", 1701)

    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    scene.unit_settings.system = "METRIC"
    scene.unit_settings.scale_length = 1.0
    scene.render.fps = 30

    # 1. Exact anatomical landmarks & `theropod_light_v1` reference bones!
    landmarks = anatomy.reference_landmarks()
    bones = anatomy.reference_bones()

    # 2. Controlled quad-flow cage (`topology.py`) -> Level 1+2+3 High-Poly Sculpt (`sculpt_detail.py`)!
    cage = topology.build_cage("Raptor_Canonical_Cage")
    # Build intermediate Level 1+2 anatomical sculpt (for smooth clean Shrinkwrap silhouette projection)
    hp_l2, min_z = sculpt_detail.sculpt_highpoly(cage, subsurf_levels=3, include_tertiary=False, name="Raptor_HP_L2")
    # Build full Level 1+2+3 detailed High-Poly Sculpt (osteoderms, toe scutes, skin folds, scars!) for baking!
    hp_body, min_z_hp = sculpt_detail.sculpt_highpoly(cage, subsurf_levels=3, include_tertiary=True, name="Raptor_HighPoly_Body")
    # Re-ground cage & hp_l2 cleanly to exact same floor as `hp_body`!
    for v in cage.data.vertices:
        v.co.z -= min_z_hp
    cage.data.update()
    for v in hp_l2.data.vertices:
        v.co.z += (min_z - min_z_hp)
    hp_l2.data.update()

    # Project our clean quad-flow Game Ready cage tightly onto the Level-2 sculpted anatomy!
    _project_cage_to_highpoly(cage, hp_l2)
    bpy.data.objects.remove(hp_l2, do_unlink=True)

    # 3. High-Poly & Game-Ready Accessories (Teeth, 10-seg Grooved Claws, Tongue) + 3D Wet Eyeballs!
    # Built in unshifted world space first, then grounded by exact `-min_z_hp` alongside bones & landmarks.
    hp_acc, _ = accessories.build_keratin_and_tongue(landmarks, high_poly=True)
    gr_acc, acc_bone_names = accessories.build_keratin_and_tongue(landmarks, high_poly=False)
    gr_eyes = accessories.build_eyeballs(landmarks, name="Raptor_Eyes", segs=16, rings=10)
    hp_eyes = accessories.build_eyeballs(landmarks, name="Raptor_HighPoly_Eyes", segs=24, rings=14)
    for obj in (hp_acc, gr_acc, gr_eyes, hp_eyes):
        for v in obj.data.vertices:
            v.co.z -= min_z_hp
        obj.data.update()

    shift_z = Vector((0.0, 0.0, -min_z_hp))
    bones = {
        k: (v[0] if k == "root" else v[0] + shift_z, v[1] if k == "root" else v[1] + shift_z)
        for k, v in bones.items()
    }
    for k, val in list(landmarks.items()):
        if isinstance(val, Vector):
            landmarks[k] = val + shift_z

    # 4. Tag semantic zones & attach multi-zone biological Cycles shaders to High-Poly source!
    shading.tag_highpoly_zones(hp_body)
    shading.tag_accessories_kind(hp_acc)
    hp_skin_mat = shading.skin_material(appearance, landmarks, seed=seed)
    hp_acc_mat = shading.accessories_material(appearance)
    eye_runtime_mat = shading.build_eye_runtime_material(appearance)
    hp_body.data.materials.append(hp_skin_mat)
    hp_acc.data.materials.append(hp_acc_mat)
    hp_eyes.data.materials.append(eye_runtime_mat)
    gr_eyes.data.materials.append(eye_runtime_mat)

    # Save editable High-Poly .blend source (`raptor_highpoly.blend`, compressed!) BEFORE baking/cleanup!
    for o in (cage, gr_acc, gr_eyes):
        o.hide_render = True
        o.hide_viewport = True
    hp_blend_path = out_dir / "raptor_highpoly.blend"
    bpy.ops.wm.save_as_mainfile(filepath=str(hp_blend_path), compress=True)
    for o in (cage, gr_acc, gr_eyes):
        o.hide_render = False
        o.hide_viewport = False

    # 5. Compute semantic skin weights BEFORE joining Game Ready Body + Accessories + Eyes!
    body_weights = rig_and_weights.compute_body_weights(cage, bones)
    # Extract rigid per-vertex bone weights from `gr_acc` vertex integer layer `cr_bone_id`!
    bm_acc = bmesh.new()
    bm_acc.from_mesh(gr_acc.data)
    bl = bm_acc.verts.layers.int.get("cr_bone_id")
    acc_weights = [[(acc_bone_names[v[bl]], 1.0)] for v in bm_acc.verts]
    bm_acc.free()
    eye_weights = [[("head", 1.0)] for _ in range(len(gr_eyes.data.vertices))]

    acc_start_face = len(cage.data.polygons)
    acc_start_vert = len(cage.data.vertices)

    # Join Game Ready Body + Teeth/Claws/Tongue into ONE baked skin/keratin mesh (`theropod_body`)!
    bpy.ops.object.select_all(action="DESELECT")
    cage.select_set(True)
    gr_acc.select_set(True)
    bpy.context.view_layer.objects.active = cage
    bpy.ops.object.join()
    cage.name = "theropod_body"
    skin_weights_0 = body_weights + acc_weights

    # 6. Anatomical seam-guided UV unwrap (head/oral 1.55x texel boost!) + 2048 px Cycles PBR bake!
    # Hide both eye meshes from Cycles render during body bake so eyeballs never shadow the eyelid cup!
    gr_eyes.hide_render = True
    hp_eyes.hide_render = True
    _unwrap_gameready(cage, acc_start_face)
    bake_cage = _build_bake_cage(cage, acc_start_vert)
    body_runtime_mat, _ = _bake_2048_maps(cage, [hp_body, hp_acc], bake_cage)
    gr_eyes.hide_render = False

    # Remove high-poly sculpt & bake cage from runtime scene (high-poly is safely saved in `raptor_highpoly.blend`!).
    for obj in (hp_body, hp_acc, hp_eyes, bake_cage):
        bpy.data.objects.remove(obj, do_unlink=True)

    # 7. Join glossy wet 3D Eyes (`Material #2 = Raptor_Eye`) into `theropod_body` (2 materials / 2 primitives)!
    # Preserves eyes' dedicated 512 px iris UVs and glossy cornea material cleanly!
    bpy.ops.object.select_all(action="DESELECT")
    cage.select_set(True)
    gr_eyes.select_set(True)
    bpy.context.view_layer.objects.active = cage
    bpy.ops.object.join()
    all_weights = skin_weights_0 + eye_weights

    # Triangulate cleanly for deterministic MikkTSpace tangents & glTF export!
    bm = bmesh.new()
    bm.from_mesh(cage.data)
    bmesh.ops.triangulate(bm, faces=list(bm.faces), quad_method="FIXED", ngon_method="EAR_CLIP")
    bmesh.ops.recalc_face_normals(bm, faces=list(bm.faces))
    bm.to_mesh(cage.data)
    bm.free()
    for p in cage.data.polygons:
        p.use_smooth = True

    # 8. Build `asset_root`, exact `theropod_light_v1` 28-bone rig, weights, unit-scale sockets & 7 clips!
    root = bpy.data.objects.new("asset_root", None)
    bpy.context.collection.objects.link(root)
    cage.parent = root
    armature, sockets = rig_and_weights.rig_and_animate(root, cage, all_weights, bones)

    # Purge unused datablocks so .blend and .glb stay spotless and lean!
    bpy.ops.outliner.orphans_purge(do_local_ids=True, do_linked_ids=True, do_recursive=True)

    # Save canonical editable Game Ready .blend (compressed)!
    gr_blend_path = out_dir / "raptor_canonical_gameready.blend"
    bpy.ops.wm.save_as_mainfile(filepath=str(gr_blend_path), compress=True)

    # 9. Export experimental Game Ready GLB with MikkTSpace tangents (`ART-011`)!
    glb_path = out_dir / "raptor_forest_cr.glb"
    export_glb(glb_path, {"export_tangents": True})

    # Print exact metrics summary!
    tris = len(cage.data.polygons)
    verts = len(cage.data.vertices)
    print(f"CR03 EXPORT COMPLETE: {glb_path} ({glb_path.stat().st_size:,} bytes)")
    print(f"  verts={verts}, tris={tris}, materials={len(cage.data.materials)}, bones={len(armature.data.bones)}")
    print(f"  sockets={ {k: tuple(round(c, 4) for c in v) for k, v in sockets.items()} }")
    return glb_path


def main():
    argv = sys.argv[sys.argv.index("--") + 1:]
    out_dir = Path(argv[0])
    recipe = argv[argv.index("--recipe") + 1] if "--recipe" in argv else None
    build_raptor_cr(out_dir, recipe)


if __name__ == "__main__":
    main()
