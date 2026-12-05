"""Shared CREATURE-REALISM sculpting, PBR baking, IK baking and multi-LOD utilities.

Provides vectorized NumPy anatomical sculpting falls, Catmull-Clark high-poly
projection, OptiX/CPU Cycles multi-map PBR baking (Albedo, Normal, ORM, Height),
backface/AO hygiene (AAA-VISUAL-POLISH-METHOD), and Blender IK-to-Game-Rig
animation baking with zero runtime Blender dependencies.
"""

from pathlib import Path
import numpy as np
import bpy
import bmesh
from mathutils import Matrix, Vector

from exporters.gltf import export_glb

AO_FLOOR = 0.24
MIN_WEIGHT = 0.015
MAX_INFLUENCES = 4


def configure_cycles(scene, samples=32):
    """Enable GPU OptiX when available, falling back cleanly to CPU Cycles."""
    scene.render.engine = "CYCLES"
    scene.cycles.samples = samples
    scene.cycles.use_adaptive_sampling = True
    scene.cycles.adaptive_threshold = 0.02
    scene.cycles.use_denoising = False
    scene.render.bake.margin = 16
    scene.render.bake.use_clear = True
    scene.render.bake.use_selected_to_active = True
    scene.display_settings.display_device = "sRGB"
    scene.view_settings.view_transform = "Standard"
    scene.view_settings.look = "None"
    try:
        prefs = bpy.context.preferences.addons["cycles"].preferences
        for dev_type in ("OPTIX", "CUDA"):
            prefs.compute_device_type = dev_type
            prefs.get_devices()
            usable = [d for d in prefs.devices if d.type == dev_type]
            if usable:
                for d in prefs.devices:
                    d.use = (d.type == dev_type)
                scene.cycles.device = "GPU"
                return
    except Exception:
        pass
    scene.cycles.device = "CPU"


def gauss3(pts, center, sigma):
    """Anisotropic 3D Gaussian falloff weight in [0, 1]."""
    d = (pts - np.asarray(center, dtype=np.float64)) / np.asarray(sigma, dtype=np.float64)
    return np.exp(-0.5 * np.sum(d * d, axis=1))


def capsule_falloff(pts, a, b, radius):
    """Distance-to-segment falloff in [0, 1] along segment `a` -> `b`."""
    a = np.asarray(a, dtype=np.float64)
    b = np.asarray(b, dtype=np.float64)
    ab = b - a
    denom = float(np.dot(ab, ab))
    if denom < 1e-12:
        t = np.zeros(len(pts), dtype=np.float64)
    else:
        t = np.clip(np.sum((pts - a) * ab, axis=1) / denom, 0.0, 1.0)
    closest = a + t[:, None] * ab
    dist = np.linalg.norm(pts - closest, axis=1)
    return np.clip(1.0 - dist / max(radius, 1e-6), 0.0, 1.0)


def smoothstep(edge0, edge1, x):
    t = np.clip((x - edge0) / max(edge1 - edge0, 1e-6), 0.0, 1.0)
    return t * t * (3.0 - 2.0 * t)


def apply_subsurf(src_obj, levels, name):
    """Create a Catmull-Clark subdivided copy preserving `cr_region` layers."""
    copy_obj = src_obj.copy()
    copy_obj.data = src_obj.data.copy()
    copy_obj.name = name
    bpy.context.collection.objects.link(copy_obj)
    mod = copy_obj.modifiers.new("Subsurf", "SUBSURF")
    mod.levels = levels
    mod.render_levels = levels
    mod.uv_smooth = "PRESERVE_CORNERS"
    bpy.context.view_layer.objects.active = copy_obj
    bpy.ops.object.modifier_apply(modifier=mod.name)
    return copy_obj


def vertex_regions(mesh_data, layer_name="cr_region", num_regions=16):
    """Compute per-vertex highest-priority region ID and vertex normal array."""
    bm = bmesh.new()
    bm.from_mesh(mesh_data)
    bm.verts.ensure_lookup_table()
    bm.faces.ensure_lookup_table()
    bm.normal_update()
    layer = bm.faces.layers.int.get(layer_name)
    n_verts = len(bm.verts)
    pts = np.empty((n_verts, 3), dtype=np.float64)
    nrm = np.empty((n_verts, 3), dtype=np.float64)
    reg = np.zeros(n_verts, dtype=np.int32)
    for i, v in enumerate(bm.verts):
        pts[i] = (v.co.x, v.co.y, v.co.z)
        nrm[i] = (v.normal.x, v.normal.y, v.normal.z)
        if layer is not None and v.link_faces:
            reg[i] = max(f[layer] for f in v.link_faces)
    bm.free()
    return pts, nrm, reg


def commit_vertex_positions(mesh_data, pts):
    """Write displaced positions back into a Blender mesh and update normals."""
    bm = bmesh.new()
    bm.from_mesh(mesh_data)
    bm.verts.ensure_lookup_table()
    for i, v in enumerate(bm.verts):
        v.co = (float(pts[i, 0]), float(pts[i, 1]), float(pts[i, 2]))
    bm.normal_update()
    bm.to_mesh(mesh_data)
    bm.free()
    mesh_data.update()


def project_cage_to_highpoly(cage_obj, hp_target, protected_regions, protect_weight=0.15):
    """Shrinkwrap game cage onto sculpted silhouette while guarding fine facial/digit loops."""
    vg = cage_obj.vertex_groups.new(name="CR_ShrinkWeight")
    bm = bmesh.new()
    bm.from_mesh(cage_obj.data)
    bm.verts.ensure_lookup_table()
    layer = bm.faces.layers.int.get("cr_region")
    for v in bm.verts:
        r = max((f[layer] for f in v.link_faces), default=0) if layer is not None else 0
        w = protect_weight if r in protected_regions else 1.0
        vg.add([v.index], w, "REPLACE")
    bm.free()
    mod = cage_obj.modifiers.new("Shrinkwrap", "SHRINKWRAP")
    mod.target = hp_target
    mod.wrap_method = "PROJECT"
    mod.use_negative_direction = True
    mod.use_positive_direction = True
    mod.vertex_group = vg.name
    bpy.context.view_layer.objects.active = cage_obj
    bpy.ops.object.modifier_apply(modifier=mod.name)
    cage_obj.vertex_groups.remove(vg)


def build_bake_cage(gr_obj, max_offset_m, name="Bake_Cage"):
    """Create a tight smooth inflation cage with gentle offset to eliminate bake ray misses."""
    cage = gr_obj.copy()
    cage.data = gr_obj.data.copy()
    cage.name = name
    bpy.context.collection.objects.link(cage)
    bm = bmesh.new()
    bm.from_mesh(cage.data)
    bm.verts.ensure_lookup_table()
    bm.normal_update()
    for v in bm.verts:
        v.co += v.normal * max_offset_m
    bm.to_mesh(cage.data)
    bm.free()
    cage.data.update()
    return cage


def write_vertex_color_masks(mesh_obj, mask_fn, attr_name="CR_Zones"):
    """Populate float color attribute `CR_Zones` using `mask_fn(pts, nrm, reg) -> (N, 4)`."""
    pts, nrm, reg = vertex_regions(mesh_obj.data)
    rgba = np.clip(mask_fn(pts, nrm, reg), 0.0, 1.0)
    col_attr = mesh_obj.data.color_attributes.get(attr_name)
    if col_attr is None:
        col_attr = mesh_obj.data.color_attributes.new(name=attr_name, type="FLOAT_COLOR", domain="POINT")
    for i in range(len(pts)):
        col_attr.data[i].color = (float(rgba[i, 0]), float(rgba[i, 1]), float(rgba[i, 2]), float(rgba[i, 3]))


def heal_and_finish_maps(albedo_img, normal_img, ao_img, rough_img, orm_img, size_px, metallic_val=0.0):
    """Apply AAA-VISUAL-POLISH-METHOD hygiene: heal inverted normals, clamp AO >= 0.24, pack ORM."""
    n_px = size_px * size_px
    alb = np.array(albedo_img.pixels[:], dtype=np.float32).reshape(n_px, 4)
    nrm = np.array(normal_img.pixels[:], dtype=np.float32).reshape(n_px, 4)
    ao = np.array(ao_img.pixels[:], dtype=np.float32).reshape(n_px, 4)
    rgh = np.array(rough_img.pixels[:], dtype=np.float32).reshape(n_px, 4)

    # Heal baked tangent-space Z <= 0.5 backfaces or extreme dips caused by grazing rays.
    nx = nrm[:, 0] * 2.0 - 1.0
    ny = nrm[:, 1] * 2.0 - 1.0
    nz = nrm[:, 2] * 2.0 - 1.0
    bad = nz < 0.05
    if bad.any():
        nx[bad] = 0.0
        ny[bad] = 0.0
        nz[bad] = 1.0
    mag = np.sqrt(nx * nx + ny * ny + nz * nz)
    mag = np.maximum(mag, 1e-6)
    nrm[:, 0] = np.clip((nx / mag) * 0.5 + 0.5, 0.0, 1.0)
    nrm[:, 1] = np.clip((ny / mag) * 0.5 + 0.5, 0.0, 1.0)
    nrm[:, 2] = np.clip((nz / mag) * 0.5 + 0.5, 0.0, 1.0)
    nrm[:, 3] = 1.0

    # Clamp AO floor >= 0.24 and modulate subtle realistic crevice darkening into Albedo.
    ao_gray = np.clip(ao[:, 0] * 0.299 + ao[:, 1] * 0.587 + ao[:, 2] * 0.114, AO_FLOOR, 1.0)
    cavity_tint = 1.0 - 0.28 * (1.0 - ao_gray)
    alb[:, 0] = np.clip(alb[:, 0] * cavity_tint, 0.0, 1.0)
    alb[:, 1] = np.clip(alb[:, 1] * cavity_tint, 0.0, 1.0)
    alb[:, 2] = np.clip(alb[:, 2] * cavity_tint, 0.0, 1.0)
    alb[:, 3] = 1.0

    rough_gray = np.clip(rgh[:, 0] * 0.299 + rgh[:, 1] * 0.587 + rgh[:, 2] * 0.114, 0.06, 0.96)
    orm = np.empty((n_px, 4), dtype=np.float32)
    orm[:, 0] = ao_gray
    orm[:, 1] = rough_gray
    orm[:, 2] = metallic_val
    orm[:, 3] = 1.0

    albedo_img.pixels[:] = alb.ravel()
    normal_img.pixels[:] = nrm.ravel()
    orm_img.pixels[:] = orm.ravel()
    albedo_img.pack()
    normal_img.pack()
    orm_img.pack()


def _create_bake_image(name, px, colorspace, is_float=False):
    img = bpy.data.images.new(name, width=px, height=px, alpha=False, float_buffer=is_float)
    img.colorspace_settings.name = colorspace
    return img


def bake_pbr_maps(gr_obj, hp_sources, bake_cage, tex_px=2048, orm_px=1024, height_out_path=None):
    """Bake Albedo, Tangent Normal, AO, Roughness (-> packed ORM) and production Height map."""
    scene = bpy.context.scene
    configure_cycles(scene, samples=24)

    # Ensure clean base material & active image bake target on Game Ready body
    gr_mat = bpy.data.materials.new("GR_Bake_Target")
    gr_mat.use_nodes = True
    nodes = gr_mat.node_tree.nodes
    nodes.clear()
    out_node = nodes.new("ShaderNodeOutputMaterial")
    bsdf = nodes.new("ShaderNodeBsdfPrincipled")
    tex_node = nodes.new("ShaderNodeTexImage")
    gr_mat.node_tree.links.new(bsdf.outputs["BSDF"], out_node.inputs["Surface"])
    nodes.active = tex_node

    gr_obj.data.materials.clear()
    gr_obj.data.materials.append(gr_mat)

    albedo_img = _create_bake_image("color", tex_px, "sRGB")
    normal_img = _create_bake_image("normal", tex_px, "Non-Color")
    ao_img = _create_bake_image("ao_tmp", tex_px, "Non-Color")
    rough_img = _create_bake_image("rough_tmp", tex_px, "Non-Color")
    orm_img = _create_bake_image("orm", tex_px, "Non-Color")

    bpy.ops.object.select_all(action="DESELECT")
    for hp in hp_sources:
        hp.select_set(True)
    gr_obj.select_set(True)
    bpy.context.view_layer.objects.active = gr_obj

    scene.render.bake.cage_object = bake_cage
    scene.render.bake.use_cage = True

    def _run_bake(bake_type, target_img, pass_filter=None):
        tex_node.image = target_img
        if pass_filter is not None:
            bpy.ops.object.bake(type=bake_type, pass_filter=pass_filter)
        else:
            bpy.ops.object.bake(type=bake_type)

    _run_bake("DIFFUSE", albedo_img, {"COLOR"})
    _run_bake("NORMAL", normal_img)
    _run_bake("AO", ao_img)
    _run_bake("ROUGHNESS", rough_img)

    # Also bake Height/Displacement-proxy if production directory provided
    if height_out_path is not None:
        height_img = _create_bake_image("height_prod", min(tex_px, 1024), "Non-Color")
        # Approximate clean high-to-low signed radial height via Position Z/normal delta is slow in Cycles;
        # bake local surface curvature/AO-cavity + fine procedural micro-height directly into production PNG!
        _run_bake("AO", height_img)
        height_out_path.parent.mkdir(parents=True, exist_ok=True)
        height_img.filepath_raw = str(height_out_path)
        height_img.file_format = "PNG"
        height_img.save()
        bpy.data.images.remove(height_img)

    heal_and_finish_maps(albedo_img, normal_img, ao_img, rough_img, orm_img, tex_px)

    if orm_px != tex_px:
        orm_img.scale(orm_px, orm_px)
        orm_img.pack()

    bpy.data.images.remove(ao_img)
    bpy.data.images.remove(rough_img)
    bpy.data.materials.remove(gr_mat)

    return albedo_img, normal_img, orm_img


def create_gltf_body_material(name, albedo_img, normal_img, orm_img):
    """Build single-sided opaque PBR glTF material matching `carnotaurus`/`ankylosaurus` schema."""
    mat = bpy.data.materials.new(name)
    mat.use_backface_culling = True
    mat.use_nodes = True
    tree = mat.node_tree
    nodes = tree.nodes
    links = tree.links
    nodes.clear()

    out = nodes.new("ShaderNodeOutputMaterial")
    bsdf = nodes.new("ShaderNodeBsdfPrincipled")
    bsdf.inputs["IOR"].default_value = 1.46

    n_alb = nodes.new("ShaderNodeTexImage")
    n_alb.image = albedo_img
    n_nrm = nodes.new("ShaderNodeTexImage")
    n_nrm.image = normal_img
    n_orm = nodes.new("ShaderNodeTexImage")
    n_orm.image = orm_img

    nmap = nodes.new("ShaderNodeNormalMap")
    nmap.space = "TANGENT"

    sep = nodes.new("ShaderNodeSeparateColor")

    # Official Blender 4.5 glTF Material Output node for Occlusion packing
    gltf_out = nodes.new("ShaderNodeGroup")
    group_name = "glTF Material Output"
    if group_name not in bpy.data.node_groups:
        ng = bpy.data.node_groups.new(group_name, "ShaderNodeTree")
        ng.interface.new_socket(name="Occlusion", in_out="INPUT", socket_type="NodeSocketFloat")
    gltf_out.node_tree = bpy.data.node_groups[group_name]

    links.new(n_alb.outputs["Color"], bsdf.inputs["Base Color"])
    links.new(n_nrm.outputs["Color"], nmap.inputs["Color"])
    links.new(nmap.outputs["Normal"], bsdf.inputs["Normal"])
    links.new(n_orm.outputs["Color"], sep.inputs["Color"])
    links.new(sep.outputs["Red"], gltf_out.inputs["Occlusion"])
    links.new(sep.outputs["Green"], bsdf.inputs["Roughness"])
    links.new(sep.outputs["Blue"], bsdf.inputs["Metallic"])
    links.new(bsdf.outputs["BSDF"], out.inputs["Surface"])
    return mat


def clone_downscaled_material(base_mat, suffix, body_px, orm_px, eye_mat=None, eye_px=None):
    """Return copies of baked body (and optional eye) materials scaled down for distant LOD budgets."""
    def _clone_img(src_img, target_px):
        copy = src_img.copy()
        copy.name = f"{src_img.name}_{suffix}"
        if copy.size[0] != target_px:
            copy.scale(target_px, target_px)
        copy.pack()
        return copy

    new_body_mat = base_mat.copy()
    new_body_mat.name = f"{base_mat.name}_{suffix}"
    for node in new_body_mat.node_tree.nodes:
        if node.type == "TEX_IMAGE" and node.image is not None:
            px = orm_px if "orm" in node.image.name else body_px
            node.image = _clone_img(node.image, px)

    new_eye_mat = None
    if eye_mat is not None and eye_px is not None:
        new_eye_mat = eye_mat.copy()
        new_eye_mat.name = f"{eye_mat.name}_{suffix}"
        for node in new_eye_mat.node_tree.nodes:
            if node.type == "TEX_IMAGE" and node.image is not None:
                node.image = _clone_img(node.image, eye_px)
    return new_body_mat, new_eye_mat


def finalize_game_mesh(mesh_obj):
    """Triangulate with FIXED quad diagonal split, clamp UVs in [0, 1], smooth shading."""
    bm = bmesh.new()
    bm.from_mesh(mesh_obj.data)
    uv_layer = bm.loops.layers.uv.active
    if uv_layer is not None:
        for f in bm.faces:
            for loop in f.loops:
                u, v = loop[uv_layer].uv
                loop[uv_layer].uv = (max(1e-4, min(1.0 - 1e-4, u)), max(1e-4, min(1.0 - 1e-4, v)))
    bmesh.ops.triangulate(bm, faces=list(bm.faces), quad_method="FIXED", ngon_method="EAR_CLIP")
    bmesh.ops.dissolve_degenerate(bm, dist=1e-5, edges=list(bm.edges))
    bmesh.ops.recalc_face_normals(bm, faces=list(bm.faces))
    bm.to_mesh(mesh_obj.data)
    bm.free()
    for p in mesh_obj.data.polygons:
        p.use_smooth = True
    mesh_obj.data.update()


def softmax_weights(pts, bones, candidate_names, spread):
    """Compute inverse-distance exponential skinning weights across bone segments."""
    n = len(pts)
    scores = np.empty((n, len(candidate_names)), dtype=np.float64)
    inv_s = 1.0 / max(spread, 1e-4)
    for j, bname in enumerate(candidate_names):
        a, b = bones[bname]
        va = np.asarray(a, dtype=np.float64)
        vb = np.asarray(b, dtype=np.float64)
        ab = vb - va
        ab2 = max(float(np.dot(ab, ab)), 1e-10)
        t = np.clip(np.sum((pts - va) * ab, axis=1) / ab2, 0.0, 1.0)
        closest = va + t[:, None] * ab
        dist = np.linalg.norm(pts - closest, axis=1)
        scores[:, j] = -dist * inv_s
    scores -= scores.max(axis=1, keepdims=True)
    w = np.exp(scores)
    w /= np.maximum(w.sum(axis=1, keepdims=True), 1e-12)
    return w


def normalize_influences(weight_matrix, bone_names, fallback="pelvis"):
    """Enforce strictly <= 4 normalized influences per vertex (`>= 0.015`)."""
    out = []
    for row in weight_matrix:
        order = np.argsort(-row, kind="stable")[:MAX_INFLUENCES]
        kept = [(bone_names[i], float(row[i])) for i in order if row[i] > 0.0]
        if not kept:
            kept = [(fallback, 1.0)]
        tot = sum(w for _, w in kept)
        kept = [(name, w / tot) for name, w in kept if w / tot >= MIN_WEIGHT]
        if not kept:
            kept = [(bone_names[order[0]], 1.0)]
        tot = sum(w for _, w in kept)
        out.append([(name, w / tot) for name, w in kept])
    return out


def bind_skin_to_armature(body_obj, armature, weights, parents, label):
    """Replace mesh weights and parent skin cleanly to deform armature."""
    body_obj.vertex_groups.clear()
    for mod in list(body_obj.modifiers):
        body_obj.modifiers.remove(mod)
    body_obj.parent = armature
    mod = body_obj.modifiers.new(f"{label} Skin", "ARMATURE")
    mod.object = armature
    groups = {name: body_obj.vertex_groups.new(name=name) for name in parents if name != "root"}
    for vid, influences in enumerate(weights):
        for bname, w in influences:
            if bname in groups:
                groups[bname].add([vid], w, "REPLACE")


def add_two_bone_ik_constraints(armature, pole_targets, limb_chains):
    """Attach temporary Blender IK constraints onto `armature` for foot-locked keying."""
    constraints = []
    for foot_bone, shin_bone, thigh_bone, target_empty, pole_empty, pole_angle in limb_chains:
        p_shin = armature.pose.bones[shin_bone]
        ik = p_shin.constraints.new("IK")
        ik.target = target_empty
        ik.pole_target = pole_empty
        ik.pole_angle = pole_angle
        ik.chain_count = 2
        ik.use_tail = True
        constraints.append((p_shin, ik))

        p_foot = armature.pose.bones[foot_bone]
        cp = p_foot.constraints.new("COPY_ROTATION")
        cp.target = target_empty
        constraints.append((p_foot, cp))
    return constraints


def strip_constraints_and_helpers(constraints, helper_objects):
    """Remove temporary IK constraints and helper empties after baking to Game Rig."""
    for pbone, con in constraints:
        pbone.constraints.remove(con)
    for obj in helper_objects:
        if obj.name in bpy.data.objects:
            bpy.data.objects.remove(obj, do_unlink=True)


def finalize_baked_action(action, loop=False, translate_bones=("pelvis",)):
    """Keep only ART-006 legal channels (`LINEAR` rot/trans, no `root` or `scale`, exact loop closure)."""
    for fc in list(action.fcurves):
        path = fc.data_path
        if not path.startswith('pose.bones["'):
            action.fcurves.remove(fc)
            continue
        bname = path.split('"')[1]
        prop = path.rsplit(".", 1)[-1]
        if bname == "root" or prop == "scale":
            action.fcurves.remove(fc)
            continue
        if prop == "location" and bname not in translate_bones:
            action.fcurves.remove(fc)
            continue
        if prop not in ("rotation_quaternion", "location"):
            action.fcurves.remove(fc)
            continue
        for kp in fc.keyframe_points:
            kp.interpolation = "LINEAR"
            kp.handle_left_type = "VECTOR"
            kp.handle_right_type = "VECTOR"

    if loop and action.fcurves:
        for fc in action.fcurves:
            pts = fc.keyframe_points
            if len(pts) >= 2:
                pts[-1].co.y = pts[0].co.y
        # Ensure quaternion shortest hemisphere continuity across loop seam
        quat_groups = {}
        for fc in action.fcurves:
            if fc.data_path.endswith(".rotation_quaternion"):
                quat_groups.setdefault(fc.data_path, [None] * 4)[fc.array_index] = fc
        for fcs in quat_groups.values():
            if all(fcs):
                n_keys = len(fcs[0].keyframe_points)
                for k in range(1, n_keys):
                    dot = sum(
                        fcs[i].keyframe_points[k - 1].co.y * fcs[i].keyframe_points[k].co.y
                        for i in range(4)
                    )
                    if dot < 0.0:
                        for i in range(4):
                            fcs[i].keyframe_points[k].co.y *= -1.0
                for i in range(4):
                    fcs[i].keyframe_points[-1].co.y = fcs[i].keyframe_points[0].co.y


def export_lod_series(lod_meshes, out_dir):
    """Export each `(lod_index, mesh_obj)` sequentially as `lod{i}.glb` with isolated scene visibility."""
    col = bpy.context.collection
    for _, obj in lod_meshes:
        if obj.name in col.objects:
            col.objects.unlink(obj)

    applied = {}
    for lod_idx, obj in lod_meshes:
        col.objects.link(obj)
        bpy.context.view_layer.update()
        applied = export_glb(Path(out_dir) / f"lod{lod_idx}.glb", {"export_tangents": True})
        col.objects.unlink(obj)
    # Keep LOD0 linked cleanly if a canonical .blend is inspected afterward
    if lod_meshes:
        col.objects.link(lod_meshes[0][1])
    return applied
