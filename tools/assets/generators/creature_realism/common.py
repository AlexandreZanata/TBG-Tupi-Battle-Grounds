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
                    d.use = d.type == dev_type
                scene.cycles.device = "GPU"
                return
    except Exception:
        pass
    scene.cycles.device = "CPU"


def gauss3(pts, center, sigma):
    """Anisotropic 3D Gaussian falloff weight in [0, 1]."""
    d = (pts - np.asarray(center, dtype=np.float64)) / np.asarray(
        sigma, dtype=np.float64
    )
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


def project_cage_to_highpoly(
    cage_obj, hp_target, protected_regions, protect_weight=0.15
):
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
    mod.wrap_method = "NEAREST_SURFACEPOINT"
    mod.use_negative_direction = True
    mod.use_positive_direction = True
    mod.vertex_group = vg.name
    bpy.context.view_layer.objects.active = cage_obj
    bpy.ops.object.modifier_apply(modifier=mod.name)
    cage_obj.vertex_groups.remove(cage_obj.vertex_groups["CR_ShrinkWeight"])


def _create_bake_image(name, px, colorspace, is_float=False):
    img = bpy.data.images.new(
        name, width=px, height=px, alpha=False, float_buffer=is_float
    )
    img.colorspace_settings.name = colorspace
    return img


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
        ng.interface.new_socket(
            name="Occlusion", in_out="INPUT", socket_type="NodeSocketFloat"
        )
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


def finalize_game_mesh(mesh_obj):
    """Triangulate with FIXED quad diagonal split, clamp UVs in [0, 1], smooth shading."""
    bm = bmesh.new()
    bm.from_mesh(mesh_obj.data)
    uv_layer = bm.loops.layers.uv.active
    if uv_layer is not None:
        for f in bm.faces:
            for loop in f.loops:
                u, v = loop[uv_layer].uv
                loop[uv_layer].uv = (
                    max(1e-4, min(1.0 - 1e-4, u)),
                    max(1e-4, min(1.0 - 1e-4, v)),
                )
    bmesh.ops.triangulate(
        bm, faces=list(bm.faces), quad_method="FIXED", ngon_method="EAR_CLIP"
    )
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
    groups = {
        name: body_obj.vertex_groups.new(name=name)
        for name in parents
        if name != "root"
    }
    for vid, influences in enumerate(weights):
        for bname, w in influences:
            if bname in groups:
                groups[bname].add([vid], w, "REPLACE")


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
                        fcs[i].keyframe_points[k - 1].co.y
                        * fcs[i].keyframe_points[k].co.y
                        for i in range(4)
                    )
                    if dot < 0.0:
                        for i in range(4):
                            fcs[i].keyframe_points[k].co.y *= -1.0
                for i in range(4):
                    fcs[i].keyframe_points[-1].co.y = fcs[i].keyframe_points[0].co.y


def export_lod_series(lod_meshes, out_dir):
    """Export each `(lod_index, mesh_obj)` sequentially as `lod{i}.glb` with isolated scene visibility."""
    applied = {}
    root = bpy.data.objects["asset_root"]
    for lod, mesh in lod_meshes:
        bpy.ops.object.select_all(action="DESELECT")
        for item in (root, *root.children_recursive):
            if item == mesh or item.type != "MESH":
                item.select_set(True)
        applied = export_glb(
            Path(out_dir) / f"lod{lod}.glb",
            {
                "export_tangents": True,
                "use_selection": True,
                "export_frame_step": 1,
            },
        )
    return applied
