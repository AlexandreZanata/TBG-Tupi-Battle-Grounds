"""Shared Creature Realism end-to-end pipeline for ridden herbivore mounts (LOD0-LOD2).

Applies the exact Raptor Creature Realism production methodology while preserving
100% rig, locomotion (v0.9.3 `limb_ik.py`), socket, saddle, and ART-010 budget parity:
  1. Anchored directly to `paleo.body.Skeleton(spec)` scaled to `anatomy.length_m` & seated at Y=0
  2. Controlled closed quad-flow cage -> Catmull-Clark L3 3-level High-Poly Sculpt
  3. Shrinkwrap LOD0 cage onto Level 2 anatomy with fine-collar protection (0 degenerate tris)
  4. Multi-zone biological Cycles shaders (`CR_Zones` + `CR_Detail`) + wet 3D Eyes (Material #2)
  5. Clamshell open-disk UV unwrap (head/crest/frill/horn/beak texel boost) + adaptive bake cage
  6. 2048 px OptiX Cycles PBR bake (2048 Albedo, 2048 Normal, 1024 ORM) + temporal `skin_finish`
  7. Clean LOD1 (<=4500 tris, 512px) and LOD2 (<=1850 tris, 256px) keeping 2 materials & UVs
  8. Exact 30-bone `herbivore_mount_family.PARENTS` rig, semantic weights (<=4 influences),
     unit-scale `socket_saddle`/`socket_rider`, and v0.9.3 `herbivore_mount.motion` clips
"""

from pathlib import Path

import bmesh
import bpy
import numpy as np
from mathutils import Vector

from generators import herbivore_mount_family as mount_family
from generators.creature_realism import common
from generators.creature_realism.raptor import skin_finish
from generators.herbivore_mount import motion as mount_motion
from generators.herbivore_mount import sockets as mount_sockets
from generators.paleo import _smaller_maps
from generators.paleo.body import Skeleton
from generators.sculpt import bake as baking
from generators.sculpt import rigging

from . import cage_ops, eyes_and_keratin


# Texture resolutions tuned for 2048px LOD0 hero fidelity while keeping LOD0+LOD1+LOD2 <= 16 MiB!
BODY_TEX_LOD0 = 2048
EYE_TEX_LODS = (512, 256, 128)
BODY_TEX_LOWER = {1: 512, 2: 256}
LOWER_LOD_TRIS = {1: 4500, 2: 1820}


def reference_frame(spec, family, length_m):
    """Compute scaled, seated (`seat.y = 0`) skeleton bones and frame helpers."""
    sk = Skeleton(spec)
    raw_len = float(sk.tail[-1][1] - sk.snout[1])
    scale = float(length_m) / max(raw_len, 1e-6)
    raw_bones = sk.bones()
    hip_r, chest_r = raw_bones["spine_01"]
    seat_y = float((hip_r + (chest_r - hip_r) * family.SEAT_ALONG)[1])

    def xf(pt):
        return Vector((float(pt[0]) * scale, (float(pt[1]) - seat_y) * scale, float(pt[2]) * scale))

    bones = {}
    for name, (h, t) in raw_bones.items():
        if name == "root":
            bones[name] = (Vector((0.0, 0.0, 0.0)), Vector((0.0, -0.10, 0.0)))
        else:
            bones[name] = (xf(h), xf(t))

    # Ground rough baseline offset using toe bottom before exact sculpted grounding
    rough_min_z = min(
        xf(sk.legs["l"][-1]).z - spec["girth"]["toe"] * scale * 0.7,
        xf(sk.arms["l"][-1]).z - spec["girth"]["arm"][3] * scale * 0.6,
    )
    z_lift = Vector((0.0, 0.0, -rough_min_z))

    def xfg(pt):
        return xf(pt) + z_lift

    bones = {
        k: (v[0] if k == "root" else v[0] + z_lift, v[1] if k == "root" else v[1] + z_lift)
        for k, v in bones.items()
    }
    return {
        "skeleton": sk,
        "spec": spec,
        "scale": scale,
        "seat_y": seat_y,
        "bones": bones,
        "xf": xfg,
    }


def _project_cage_to_highpoly(cage_obj, hp_obj, extra_protected=()):
    """Project clean quad-flow LOD0 cage onto L2 anatomy while guarding fine collars (0 degenerate tris)."""
    protected = set(cage_ops.EYELID_NOSTRIL_REGIONS) | set(cage_ops.FOOT_REGIONS) | set(extra_protected)
    bm = bmesh.new()
    bm.from_mesh(cage_obj.data)
    bm.verts.ensure_lookup_table()
    reg_layer = bm.faces.layers.int.get("cr_region")
    weights = {}
    for v in bm.verts:
        min_e = min((e.calc_length() for e in v.link_edges), default=0.025)
        in_fine = (
            any(f[reg_layer] in protected for f in v.link_faces)
            if reg_layer is not None
            else False
        )
        if min_e < 0.010 or (in_fine and min_e < 0.016):
            weights[v.index] = 0.0
        elif min_e < 0.020:
            weights[v.index] = (min_e - 0.010) / 0.010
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


def _unwrap_gameready(body_obj, acc_start_face, neck_split_y, tail_split_y, head_boost=1.60):
    """Anatomical clamshell open-disk UV unwrap with boosted head/crest/frill/horn texel density."""
    bm = bmesh.new()
    bm.from_mesh(body_obj.data)
    bm.faces.ensure_lookup_table()
    reg_layer = bm.faces.layers.int.get("cr_region")

    island_of = {}
    projected_faces = set()
    head_boost_ids = {
        cage_ops.REGION_HEAD,
        cage_ops.REGION_JAW,
        cage_ops.REGION_EYELID,
        cage_ops.REGION_NOSTRIL,
        cage_ops.REGION_ORAL_UPPER,
        cage_ops.REGION_ORAL_LOWER,
        cage_ops.REGION_ORAL_THROAT,
        cage_ops.REGION_BEAK_UPPER,
        cage_ops.REGION_BEAK_LOWER,
        cage_ops.REGION_CREST,
        cage_ops.REGION_CREST_RIM,
        cage_ops.REGION_FRILL,
        cage_ops.REGION_FRILL_RIM,
        cage_ops.REGION_HORN_BASE,
        cage_ops.REGION_HORN,
    }

    for f in bm.faces:
        if f.index >= acc_start_face:
            island_of[f.index] = "acc"
            projected_faces.add(f.index)
            continue
        rid = f[reg_layer] if reg_layer is not None else cage_ops.REGION_BODY
        c = f.calc_center_median()
        side = "l" if c.x >= 0.0 else "r"
        if rid in cage_ops.ORAL_REGIONS:
            island_of[f.index] = f"oral_{rid}"
        elif rid == cage_ops.REGION_EYELID:
            island_of[f.index] = f"eyelid_{side}"
        elif rid == cage_ops.REGION_NOSTRIL:
            island_of[f.index] = f"nostril_{side}"
        elif rid in (cage_ops.REGION_CREST, cage_ops.REGION_CREST_RIM):
            island_of[f.index] = f"crest_{side}"
        elif rid in (cage_ops.REGION_FRILL, cage_ops.REGION_FRILL_RIM):
            # Split frill cleanly into front face vs back face + left/right so zero overlap!
            face_side = "front" if f.normal.y < 0.15 else "back"
            island_of[f.index] = f"frill_{face_side}_{side}"
        elif rid in (cage_ops.REGION_HORN, cage_ops.REGION_HORN_BASE):
            # Split each horn longitudinally along top/bottom so curved cones unroll flat!
            half = "top" if f.normal.z >= 0.0 else "bot"
            which = "nasal" if abs(c.x) < 0.06 else side
            island_of[f.index] = f"horn_{which}_{half}"
        elif rid == cage_ops.REGION_BEAK_UPPER:
            island_of[f.index] = f"beak_u_{side}"
        elif rid == cage_ops.REGION_BEAK_LOWER:
            island_of[f.index] = f"beak_l_{side}"
        elif rid == cage_ops.REGION_HEAD:
            island_of[f.index] = f"head_{side}"
        elif rid == cage_ops.REGION_JAW:
            island_of[f.index] = f"jaw_{side}"
        elif rid == cage_ops.REGION_TAIL:
            island_of[f.index] = f"tail_{'tip' if c.y > tail_split_y else 'root'}_{side}"
        elif rid in (cage_ops.REGION_HIND_L, cage_ops.REGION_HIND_R):
            island_of[f.index] = f"hind_{rid}"
        elif rid in (cage_ops.REGION_FORE_L, cage_ops.REGION_FORE_R):
            island_of[f.index] = f"fore_{rid}"
        elif rid in (
            cage_ops.REGION_HIND_FOOT_L,
            cage_ops.REGION_HIND_FOOT_R,
            cage_ops.REGION_FORE_FOOT_L,
            cage_ops.REGION_FORE_FOOT_R,
        ):
            # Clean dorsal/sole clamshell split prevents closed multi-toe UV collapse!
            island_of[f.index] = f"foot_{'top' if f.normal.z >= -0.10 else 'sole'}_{rid}"
        else:
            part = "neck" if c.y < neck_split_y else "torso"
            island_of[f.index] = f"{part}_{side}"

    # Mark seams between islands + inner medial cut along every tubular limb!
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
        if ia.startswith("hind_") or ia.startswith("fore_") or (
            ia.startswith("foot_top_") and (e.verts[0].co.z + e.verts[1].co.z) * 0.5 > 0.08
        ):
            c0 = (e.verts[0].co + e.verts[1].co) * 0.5
            n_avg = (fs[0].normal + fs[1].normal).normalized()
            inward = -1.0 if c0.x > 0.0 else 1.0
            if n_avg.x * inward > 0.58:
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
    if projected_faces:
        bpy.ops.mesh.select_all(action="INVERT")
        bpy.ops.uv.smart_project(
            angle_limit=1.15, island_margin=0.0, area_weight=0.0,
            correct_aspect=True, scale_to_bounds=False,
        )
    bpy.ops.mesh.select_all(action="SELECT")
    bpy.ops.uv.average_islands_scale()
    bpy.ops.object.mode_set(mode="OBJECT")

    # Boost UV texel density for head/crest/frill/horns/beak/eyes so close-ups look AAA!
    bm = bmesh.new()
    bm.from_mesh(body_obj.data)
    uv_layer = bm.loops.layers.uv.verify()
    reg_layer = bm.faces.layers.int.get("cr_region")
    for f in bm.faces:
        rid = f[reg_layer] if (reg_layer is not None and f.index < acc_start_face) else -1
        if rid in head_boost_ids:
            for lp in f.loops:
                lp[uv_layer].uv *= head_boost
        elif f.index >= acc_start_face:
            for lp in f.loops:
                lp[uv_layer].uv *= 1.30
    bm.to_mesh(body_obj.data)
    bm.free()

    bpy.ops.object.mode_set(mode="EDIT")
    bpy.ops.mesh.select_all(action="SELECT")
    bpy.ops.uv.pack_islands(margin=0.0038, rotate=True, shape_method="CONCAVE", scale=True)
    bpy.ops.object.mode_set(mode="OBJECT")


def _build_bake_cage(body_obj, acc_start_vert, scale_hint=1.0):
    """Per-region adaptive bake cage so rays never cross tight mouth/eyelid/horn gaps."""
    cage = bpy.data.objects.new("CR_Bake_Cage", body_obj.data.copy())
    bpy.context.collection.objects.link(cage)
    bm = bmesh.new()
    bm.from_mesh(cage.data)
    reg_layer = bm.faces.layers.int.get("cr_region")
    tight_ids = (
        cage_ops.REGION_ORAL_UPPER,
        cage_ops.REGION_ORAL_LOWER,
        cage_ops.REGION_ORAL_THROAT,
        cage_ops.REGION_EYELID,
        cage_ops.REGION_NOSTRIL,
    )
    med_ids = (
        cage_ops.REGION_HIND_FOOT_L,
        cage_ops.REGION_HIND_FOOT_R,
        cage_ops.REGION_FORE_FOOT_L,
        cage_ops.REGION_FORE_FOOT_R,
        cage_ops.REGION_HORN,
        cage_ops.REGION_FRILL_RIM,
        cage_ops.REGION_CREST_RIM,
        cage_ops.REGION_BEAK_UPPER,
        cage_ops.REGION_BEAK_LOWER,
    )
    v_reg = {}
    if reg_layer is not None:
        for f in bm.faces:
            rid = f[reg_layer]
            for v in f.verts:
                if rid in tight_ids:
                    v_reg[v.index] = rid
                elif v.index not in v_reg or (rid in med_ids and v_reg[v.index] not in tight_ids):
                    v_reg[v.index] = rid
    bm.free()

    normals = [v.normal.copy() for v in cage.data.vertices]
    for i, v in enumerate(cage.data.vertices):
        if i >= acc_start_vert:
            extrude = 0.0024 * scale_hint
        elif v_reg.get(i) in tight_ids:
            extrude = 0.0038 * scale_hint
        elif v_reg.get(i) in med_ids:
            extrude = 0.015 * scale_hint
        else:
            extrude = 0.024 * scale_hint
        v.co = v.co + normals[i] * extrude
    cage.data.update()
    return cage


def _bake_body_maps(body_obj, sources, cage_obj, mat_name, ao_dist=0.35, size=BODY_TEX_LOD0):
    """Bake 2048px Albedo + 2048px Normal + 1024px ORM via Cycles OptiX GPU + temporal skin finish."""
    scene = bpy.context.scene
    scene.render.engine = "CYCLES"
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

    orm_size = size // 2
    maps = baking.images(size)
    roughness = baking.new_image("bake_roughness", size, "Non-Color")
    occlusion = baking.new_image("bake_occlusion", orm_size, "Non-Color")

    body_obj.data.materials.clear()
    mat = baking.runtime_material(maps)
    mat.name = mat_name
    body_obj.data.materials.append(mat)

    scene.world = bpy.data.worlds.new("CR_Bake_World")
    scene.world.light_settings.distance = ao_dist
    scene.cycles.seed = 0
    scene.render.bake.margin = 20
    scene.render.bake.margin_type = "EXTEND"

    bake_plan = [
        (maps["normal"], "NORMAL", None, 8, True),
        (maps["color"], "DIFFUSE", {"COLOR"}, 8, True),
        (roughness, "ROUGHNESS", None, 8, True),
        (occlusion, "AO", None, 28, False),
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
    # Apply Raptor's temporal stability dry-scale finish (eliminates sandy normal shimmer in motion!)
    surface_maps = {key: baking.pixels(maps[key]) for key in ("color", "normal", "orm")}
    skin_finish.finish(**surface_maps)
    for key, pixels in surface_maps.items():
        baking.store(maps[key], pixels)

    mat.node_tree.nodes.remove(mat.node_tree.nodes["bake_target"])
    for img in (roughness, occlusion):
        bpy.data.images.remove(img)
    baking.pack(maps)
    return mat, maps


def _ensure_outward_winding(bm):
    """Guarantee positive signed volume (outward normals) on every closed connected shell."""
    seen = set()
    for start in bm.faces:
        if start in seen:
            continue
        comp = []
        stack = [start]
        seen.add(start)
        while stack:
            f = stack.pop()
            comp.append(f)
            for e in f.edges:
                for nf in e.link_faces:
                    if nf not in seen:
                        seen.add(nf)
                        stack.append(nf)
        vol = 0.0
        for f in comp:
            vs = f.verts
            if len(vs) >= 3:
                v0 = vs[0].co
                for i in range(1, len(vs) - 1):
                    vol += v0.dot(vs[i].co.cross(vs[i + 1].co))
        if vol < 0.0:
            bmesh.ops.reverse_faces(bm, faces=comp)


def _triangulate_clean(obj):
    bm = bmesh.new()
    bm.from_mesh(obj.data)
    uv_layer = bm.loops.layers.uv.active
    if uv_layer is not None:
        for f in bm.faces:
            for lp in f.loops:
                u, v = lp[uv_layer].uv
                lp[uv_layer].uv = (max(1e-4, min(1.0 - 1e-4, u)), max(1e-4, min(1.0 - 1e-4, v)))
    bmesh.ops.triangulate(bm, faces=list(bm.faces), quad_method="FIXED", ngon_method="EAR_CLIP")
    bmesh.ops.dissolve_degenerate(bm, dist=1e-5, edges=list(bm.edges))
    bmesh.ops.recalc_face_normals(bm, faces=list(bm.faces))
    _ensure_outward_winding(bm)
    bm.to_mesh(obj.data)
    bm.free()
    for p in obj.data.polygons:
        p.use_smooth = True
    obj.data.update()


def _make_lower_lod(body_lod0, eye_lod_obj, lod_idx, target_tris, maps_lod0, eye_mat, label, compute_body_weights_fn, bones):
    """Create a clean LOD1/LOD2 preserving both materials (Body + 3D Eyes), UVs, and weights."""
    body_copy = bpy.data.objects.new(f"{label}_Body_LOD{lod_idx}", body_lod0.data.copy())
    bpy.context.collection.objects.link(body_copy)

    # Decimate ONLY the body mesh (before joining low-poly eyes) so eyes never distort or collapse!
    eye_tris = len(eye_lod_obj.data.polygons) * 2
    body_target = max(600, target_tris - eye_tris)
    cur_tris = sum(max(1, len(p.vertices) - 2) for p in body_copy.data.polygons)
    if cur_tris > body_target:
        mod = body_copy.modifiers.new("Decimate", "DECIMATE")
        mod.ratio = max(0.05, min(1.0, body_target / cur_tris))
        mod.use_collapse_triangulate = True
        bpy.context.view_layer.objects.active = body_copy
        bpy.ops.object.modifier_apply(modifier=mod.name)

    _triangulate_clean(body_copy)
    # Assign downsampled body material
    small_maps = _smaller_maps(maps_lod0, BODY_TEX_LOWER[lod_idx], lod_idx)
    body_mat = baking.runtime_material(small_maps)
    body_mat.name = f"{label}_Skin_LOD{lod_idx}"
    body_copy.data.materials.clear()
    body_copy.data.materials.append(body_mat)

    body_weights = compute_body_weights_fn(body_copy, bones)
    eye_weights = [[("head", 1.0)] for _ in range(len(eye_lod_obj.data.vertices))]

    eye_lod_obj.data.materials.clear()
    eye_lod_obj.data.materials.append(eye_mat)

    bpy.ops.object.select_all(action="DESELECT")
    body_copy.select_set(True)
    eye_lod_obj.select_set(True)
    bpy.context.view_layer.objects.active = body_copy
    bpy.ops.object.join()
    body_copy.name = f"{label}_LOD{lod_idx}"

    _triangulate_clean(body_copy)
    # Attach weights cleanly (re-evaluated after join? Wait: triangulate on already-triangulated mesh keeps verts!)
    # Even safer: assign vertex groups BEFORE joining so Blender carries exact per-vertex weights through join/triangulate!
    return body_copy, body_weights + eye_weights


def _attach_vgroups(obj, weights):
    obj.vertex_groups.clear()
    names = sorted({bname for row in weights for bname, _ in row})
    groups = {name: obj.vertex_groups.new(name=name) for name in names}
    for vid, row in enumerate(weights):
        for bname, w in row:
            groups[bname].add([vid], w, "REPLACE")


def _extract_vgroups(obj):
    names = [vg.name for vg in obj.vertex_groups]
    out = []
    for v in obj.data.vertices:
        row = [(names[g.group], float(g.weight)) for g in v.groups if g.weight > 1e-6]
        if not row:
            row = [("pelvis", 1.0)]
        out.append(row)
    return out


def build_herbivore_cr(
    recipe,
    out_dir,
    family,
    forms,
    strikes,
    species_ops,
    source_dir=None,
    clay_only_path=None,
):
    """Run the full Creature Realism pipeline for one Parasaurolophus or Triceratops form.

    `species_ops` provides:
      - `build_cage(frame, stage, name)` -> `(cage_obj, landmarks)`
      - `sculpt_highpoly(cage_obj, landmarks, stage, subsurf_levels, include_tertiary, name)` -> `(hp_obj, min_z)`
      - `build_accessories(landmarks, stage, high_poly)` -> `(acc_obj, bone_names)`
      - `tag_highpoly_zones(hp_obj, landmarks, stage)` -> None
      - `skin_material(appearance, landmarks, stage, seed)` -> Blender Material
      - `eye_config()` -> dict (`pupil_rx`, `pupil_ry`, `iris_r`, `warm_tint`)
      - `compute_body_weights(obj, bones, landmarks, stage)` -> list of `[(bone, w), ...]`
      - `uv_splits(landmarks)` -> `(neck_split_y, tail_split_y, head_boost)`
      - `extra_shrinkwrap_protected()` -> tuple of region IDs
    """
    stage = mount_family.stage(recipe)
    species_name = family.FAMILY.split("_")[0].title()
    stage_name = mount_family.STAGES[stage].title()
    label = f"{species_name}{stage_name}"
    spec = {**forms[stage], "label": label}
    anatomy = recipe["sections"]["anatomy"]
    appearance = recipe["sections"]["appearance"]
    seed = int(recipe["seed"])

    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.context.preferences.filepaths.save_version = 0
    scene = bpy.context.scene
    scene.unit_settings.system = "METRIC"
    scene.unit_settings.scale_length = 1.0
    scene.render.fps = 30

    # 1. Exact scaled, seated skeleton frame matching v0.9.3 rig contract!
    frame = reference_frame(spec, family, anatomy["length_m"])
    bones = frame["bones"]

    # 2. Controlled closed quad-flow cage -> Level-2 & Level-3 High-Poly Sculpt
    cage, landmarks = species_ops.build_cage(frame, stage, name=f"{label}_Canonical_Cage")
    hp_l2, min_z_l2 = species_ops.sculpt_highpoly(
        cage, landmarks, stage, subsurf_levels=2, include_tertiary=False, name=f"{label}_HP_L2"
    )
    hp_body, min_z_hp = species_ops.sculpt_highpoly(
        cage, landmarks, stage, subsurf_levels=3, include_tertiary=True, name=f"{label}_HighPoly_Body"
    )

    # Ground cage, hp_l2, bones, and landmarks cleanly to exact `min_z_hp = 0.0`!
    for v in cage.data.vertices:
        v.co.z -= min_z_hp
    cage.data.update()
    for v in hp_l2.data.vertices:
        v.co.z += (min_z_l2 - min_z_hp)
    hp_l2.data.update()

    # Fast Clay-Only gate export (for Stage 3 visual review before baking!)
    if clay_only_path is not None:
        hp_eyes = eyes_and_keratin.build_herbivore_eyeballs(
            landmarks["eye_center_l"] - Vector((0.0, 0.0, min_z_hp)),
            landmarks["eye_center_r"] - Vector((0.0, 0.0, min_z_hp)),
            landmarks["eye_gaze_l"],
            landmarks["eye_gaze_r"],
            landmarks["eye_radius"],
            landmarks["head_up"],
            name=f"{label}_HP_Eyes",
            segs=20,
            rings=12,
        )
        hp_acc, _ = species_ops.build_accessories(landmarks, stage, high_poly=True)
        for v in hp_acc.data.vertices:
            v.co.z -= min_z_hp
        hp_acc.data.update()
        for obj in (cage, hp_l2):
            bpy.data.objects.remove(obj, do_unlink=True)
        Path(clay_only_path).parent.mkdir(parents=True, exist_ok=True)
        bpy.ops.wm.save_as_mainfile(filepath=str(clay_only_path), compress=True)
        return {}

    # Project Game-Ready quad cage onto Level-2 sculpted anatomy (protecting tight collars -> 0 degen tris)
    _project_cage_to_highpoly(cage, hp_l2, extra_protected=species_ops.extra_shrinkwrap_protected())
    bpy.data.objects.remove(hp_l2, do_unlink=True)

    # 3. Closed-manifold Accessories (Tongue + Hoof Unguals) & Wet 3D Eyeballs!
    hp_acc, _ = species_ops.build_accessories(landmarks, stage, high_poly=True)
    gr_acc, acc_bone_names = species_ops.build_accessories(landmarks, stage, high_poly=False)
    gr_eyes = eyes_and_keratin.build_herbivore_eyeballs(
        landmarks["eye_center_l"],
        landmarks["eye_center_r"],
        landmarks["eye_gaze_l"],
        landmarks["eye_gaze_r"],
        landmarks["eye_radius"],
        landmarks["head_up"],
        name=f"{label}_Eyes_LOD0",
        segs=14,
        rings=8,
    )
    hp_eyes = eyes_and_keratin.build_herbivore_eyeballs(
        landmarks["eye_center_l"],
        landmarks["eye_center_r"],
        landmarks["eye_gaze_l"],
        landmarks["eye_gaze_r"],
        landmarks["eye_radius"],
        landmarks["head_up"],
        name=f"{label}_HP_Eyes",
        segs=20,
        rings=12,
    )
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
        if isinstance(val, Vector) and not k.endswith("_dir") and not k.endswith("_up") and "gaze" not in k:
            landmarks[k] = val + shift_z
    landmarks["bones"] = bones

    # 4. Tag High-Poly biological zones & build multi-zone Cycles shaders!
    species_ops.tag_highpoly_zones(hp_body, landmarks, stage)
    eyes_and_keratin.tag_accessories_kind(hp_acc)
    hp_skin_mat = species_ops.skin_material(appearance, landmarks, stage, seed=seed)
    hp_acc_mat = eyes_and_keratin.accessories_material(appearance, name=f"{label}_Acc_HP")
    eye_cfg = species_ops.eye_config()
    eye_mat_lod0 = eyes_and_keratin.build_herbivore_eye_material(
        appearance, name=f"{label}_Eye", size=EYE_TEX_LODS[0], **eye_cfg
    )
    hp_body.data.materials.append(hp_skin_mat)
    hp_acc.data.materials.append(hp_acc_mat)
    hp_eyes.data.materials.append(eye_mat_lod0)
    gr_eyes.data.materials.append(eye_mat_lod0)

    if source_dir is not None:
        source_dir = Path(source_dir)
        source_dir.mkdir(parents=True, exist_ok=True)
        for o in (cage, gr_acc, gr_eyes):
            o.hide_render = True
            o.hide_viewport = True
        bpy.ops.wm.save_as_mainfile(filepath=str(source_dir / f"{recipe['id']}_highpoly.blend"), compress=True)
        for o in (cage, gr_acc, gr_eyes):
            o.hide_render = False
            o.hide_viewport = False

    # 5. Compute semantic skin weights BEFORE joining accessories & eyes!
    body_weights = species_ops.compute_body_weights(cage, bones, landmarks, stage)
    bm_acc = bmesh.new()
    bm_acc.from_mesh(gr_acc.data)
    bl = bm_acc.verts.layers.int.get("cr_bone_id")
    acc_weights = [[(acc_bone_names[v[bl]], 1.0)] for v in bm_acc.verts]
    bm_acc.free()
    eye_weights = [[("head", 1.0)] for _ in range(len(gr_eyes.data.vertices))]

    _attach_vgroups(cage, body_weights)
    _attach_vgroups(gr_acc, acc_weights)
    _attach_vgroups(gr_eyes, eye_weights)

    acc_start_face = len(cage.data.polygons)
    acc_start_vert = len(cage.data.vertices)

    # Join Body + Accessories (`tongue` + `hooves`) into single body surface before UV & Bake!
    bpy.ops.object.select_all(action="DESELECT")
    cage.select_set(True)
    gr_acc.select_set(True)
    bpy.context.view_layer.objects.active = cage
    bpy.ops.object.join()
    cage.name = f"{label}_Body_Only"

    # 6. Clamshell open-disk UV unwrap + Adaptive Bake Cage + 2048px Cycles OptiX Bake!
    gr_eyes.hide_render = True
    hp_eyes.hide_render = True
    neck_split_y, tail_split_y, head_boost = species_ops.uv_splits(landmarks)
    _unwrap_gameready(cage, acc_start_face, neck_split_y, tail_split_y, head_boost=head_boost)
    bake_cage = _build_bake_cage(cage, acc_start_vert, scale_hint=frame["scale"])
    _, maps_lod0 = _bake_body_maps(
        cage,
        [hp_body, hp_acc],
        bake_cage,
        mat_name=f"{label}_Skin",
        ao_dist=0.065 * anatomy["length_m"],
        size=BODY_TEX_LOD0,
    )
    gr_eyes.hide_render = False

    for obj in (hp_body, hp_acc, hp_eyes, bake_cage):
        bpy.data.objects.remove(obj, do_unlink=True)

    # 7. Create LOD1 and LOD2 from the UV-mapped, weighted body mesh BEFORE joining LOD0 eyes!
    lower_lods = []
    for lod_idx in (1, 2):
        body_copy = bpy.data.objects.new(f"{label}_Body_LOD{lod_idx}", cage.data.copy())
        bpy.context.collection.objects.link(body_copy)
        # Preserve vertex groups automatically via `object.copy()` instead!
        bpy.data.objects.remove(body_copy, do_unlink=True)
        body_copy = cage.copy()
        body_copy.data = cage.data.copy()
        body_copy.name = f"{label}_Body_LOD{lod_idx}"
        bpy.context.collection.objects.link(body_copy)

        segs_e, rings_e = (10, 6) if lod_idx == 1 else (8, 5)
        eye_lod = eyes_and_keratin.build_herbivore_eyeballs(
            landmarks["eye_center_l"],
            landmarks["eye_center_r"],
            landmarks["eye_gaze_l"],
            landmarks["eye_gaze_r"],
            landmarks["eye_radius"],
            landmarks["head_up"],
            name=f"{label}_Eyes_LOD{lod_idx}",
            segs=segs_e,
            rings=rings_e,
        )
        _attach_vgroups(eye_lod, [[("head", 1.0)] for _ in range(len(eye_lod.data.vertices))])
        eye_mat_l = eyes_and_keratin.build_herbivore_eye_material(
            appearance, name=f"{label}_Eye_LOD{lod_idx}", size=EYE_TEX_LODS[lod_idx], **eye_cfg
        )
        eye_lod.data.materials.clear()
        eye_lod.data.materials.append(eye_mat_l)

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
        body_mat_l.name = f"{label}_Skin_LOD{lod_idx}"
        body_copy.data.materials.clear()
        body_copy.data.materials.append(body_mat_l)

        bpy.ops.object.select_all(action="DESELECT")
        body_copy.select_set(True)
        eye_lod.select_set(True)
        bpy.context.view_layer.objects.active = body_copy
        bpy.ops.object.join()
        body_copy.name = f"{label}_LOD{lod_idx}"
        _triangulate_clean(body_copy)
        lower_lods.append((lod_idx, body_copy))

    # 8. Join glossy 3D Eyes (`Material #2`) into LOD0 and triangulate cleanly!
    bpy.ops.object.select_all(action="DESELECT")
    cage.select_set(True)
    gr_eyes.select_set(True)
    bpy.context.view_layer.objects.active = cage
    bpy.ops.object.join()
    cage.name = f"{label}_LOD0"
    _triangulate_clean(cage)

    # 9. Build `asset_root`, exact 30-bone rig, normalize weights (<=4 influences!), sockets & clips!
    root = bpy.data.objects.new("asset_root", None)
    bpy.context.collection.objects.link(root)
    parents = mount_family.PARENTS
    armature = rigging.create(root, bones, parents, label)

    all_lods = [(0, cage), *lower_lods]
    for lod_idx, mesh_obj in all_lods:
        raw_w = _extract_vgroups(mesh_obj)
        # Re-enforce strictly <= 4 normalized influences >= 0.015 (especially after Decimate on LOD1/LOD2!)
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
        mesh_obj.vertex_groups.clear()
        rigging.bind(mesh_obj, armature, clean_w, parents, label)

    # Exact unit-scale `socket_saddle` & `socket_rider` raycast on LOD0 back (`herbivore_mount.sockets`)
    mount_sockets.place(armature, cage, bones, family.SEAT_ALONG)

    # Exact v0.9.3 anatomical locomotion & strike clips (`herbivore_mount.motion` + `limb_ik.py`!)
    library = mount_motion.MountLibrary(spec, family.LOCOMOTION, family.CONTACT, strikes)
    mount_motion.bake(armature, bones, library)

    bpy.ops.outliner.orphans_purge(do_local_ids=True, do_linked_ids=True, do_recursive=True)

    if source_dir is not None:
        bpy.ops.wm.save_as_mainfile(
            filepath=str(Path(source_dir) / f"{recipe['id']}_canonical_gameready.blend"),
            compress=True,
        )

    if out_dir is not None:
        return common.export_lod_series(all_lods, out_dir)
    return {}
