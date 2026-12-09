"""Creature Realism build of one Frontier Fauna species (ADR-0069).

Cage -> L2/L3 sculpt -> cage projection -> accessories and 3D eyes -> zone masks and
biological shaders -> semantic weights -> clamshell unwrap -> 2048 px Cycles bake ->
LOD1/LOD2 -> Game Rig (paleo joint naming) -> 30 Hz clips -> `lod{0,1,2}.glb`.
Set `TBG_FAUNA_CLAY=<file.blend>` to stop after the sculpt for a clay review.
"""

import os
from pathlib import Path

import bmesh
import bpy
from mathutils import Vector, kdtree

from generators import frontier_fauna_family as family
from generators.creature_realism import common
from generators.creature_realism.herbivores import eyes_and_keratin
from generators.creature_realism.herbivores.pipeline import (BODY_TEX_LOD0, BODY_TEX_LOWER, EYE_TEX_LODS,
                                                              LOWER_LOD_TRIS, _attach_vgroups, _bake_body_maps,
                                                              _build_bake_cage, _extract_vgroups,
                                                              _project_cage_to_highpoly, _triangulate_clean,
                                                              _unwrap_gameready)
from generators.paleo import _smaller_maps
from generators.sculpt import bake as baking
from generators.sculpt import rigging

from . import accessories, anatomy, motion, sculpt, shading, species, topology, weights
from .head import REGION_EAR


def _key(template):
    for key in family.SPECIES:
        if family.template_name(key) == template:
            return key
    raise KeyError(template)


def _eyes(marks, name, segs, rings):
    return eyes_and_keratin.build_herbivore_eyeballs(
        marks["eye_center_l"], marks["eye_center_r"], marks["eye_gaze_l"], marks["eye_gaze_r"],
        marks["eye_radius"], marks["head_up"], name=name, segs=segs, rings=rings)


def _shift(obj, dz):
    for v in obj.data.vertices:
        v.co.z += dz
    obj.data.update()


def _clean_weights(raw, parents):
    out = []
    for row in raw:
        row.sort(key=lambda pair: -pair[1])
        row = [(b, w) for b, w in row[:4] if w > 0.0 and b in parents and b != "root"] or [("pelvis", 1.0)]
        tot = sum(w for _, w in row)
        row = [(b, w / tot) for b, w in row if w / tot >= weights.MIN_WEIGHT] or [("pelvis", 1.0)]
        tot = sum(w for _, w in row)
        out.append([(b, w / tot) for b, w in row])
    return out


def _separate_collapsed(obj, before, tolerance=2e-4, keep=0.6):
    """Thin flaps (frills, crests, ears) can project both faces onto one surface point, which
    welds into a non-manifold LOD0 (ART-003-I01); such vertices move back toward the cage."""
    verts = obj.data.vertices
    tree = kdtree.KDTree(len(verts))
    for v in verts:
        tree.insert(v.co, v.index)
    tree.balance()
    collapsed = {i for v in verts for _, i, _ in tree.find_range(v.co, tolerance) if i != v.index}
    for i in collapsed:
        verts[i].co = verts[i].co.lerp(before[i], keep)
    obj.data.update()
    return len(collapsed)


def build(recipe, out_dir=None):
    key = _key(recipe["template"])
    spec = species.get(key)
    label = "".join(part.title() for part in key.split("_"))
    anatomy_sec = recipe["sections"]["anatomy"]
    appearance = recipe["sections"]["appearance"]
    length = float(anatomy_sec["length_m"])
    seed = int(recipe["seed"])
    spec.update(label=label, seed=seed, size=length)
    family_spec = family.SPECIES[key]

    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.context.preferences.filepaths.save_version = 0
    scene = bpy.context.scene
    scene.unit_settings.system = "METRIC"
    scene.unit_settings.scale_length = 1.0
    scene.render.fps = 30

    frame = anatomy.reference_frame(spec, length)
    cage, marks = topology.build_cage(frame, f"{label}_Cage")
    hp_l2, min_l2 = sculpt.sculpt_highpoly(cage, marks, levels=2, tertiary=False, name=f"{label}_HP_L2")
    hp_body, min_hp = sculpt.sculpt_highpoly(cage, marks, levels=3, tertiary=True, name=f"{label}_HP_Body")
    _shift(cage, -min_hp)
    _shift(hp_l2, min_l2 - min_hp)
    shift = Vector((0.0, 0.0, -min_hp))
    bones = {k: (v[0], v[1]) if k == "root" else (v[0] + shift, v[1] + shift) for k, v in marks["bones"].items()}
    for k, val in list(marks.items()):
        if isinstance(val, Vector) and "gaze" not in k and k not in ("head_fwd", "head_up"):
            marks[k] = val + shift
    marks["bones"] = bones
    marks["keratin"] = [(b, c + shift, d, rx, rt, rb) for b, c, d, rx, rt, rb in marks["keratin"]]
    marks["hands"] = [(b, h + shift, t + shift, s) for b, h, t, s in marks["hands"]]
    marks["upper_lips"] = [(a + shift, c + shift, al) for a, c, al in marks["upper_lips"]]
    marks["lower_lips"] = [(a + shift, c + shift, al) for a, c, al in marks["lower_lips"]]
    marks["tongue"] = [(c + shift, w, t) for c, w, t in marks["tongue"]]
    marks["stations"] = [(t, y, cz - min_hp, rx, rt, rb) for t, y, cz, rx, rt, rb in marks["stations"]]

    clay = os.environ.get("TBG_FAUNA_CLAY")
    if clay:
        hp_eyes = _eyes(marks, f"{label}_HP_Eyes", 20, 12)
        hp_acc, _ = accessories.build(marks, high_poly=True)
        bpy.data.objects.remove(hp_l2, do_unlink=True)
        cage.hide_render = True
        Path(clay).parent.mkdir(parents=True, exist_ok=True)
        bpy.ops.wm.save_as_mainfile(filepath=str(clay), compress=True)
        return {}

    before = [v.co.copy() for v in cage.data.vertices]
    _project_cage_to_highpoly(cage, hp_l2, extra_protected=(REGION_EAR,))
    _separate_collapsed(cage, before)
    bpy.data.objects.remove(hp_l2, do_unlink=True)

    hp_acc, _ = accessories.build(marks, high_poly=True)
    gr_acc, acc_bones = accessories.build(marks, high_poly=False)
    gr_eyes = _eyes(marks, f"{label}_Eyes_LOD0", 14, 8)
    hp_eyes = _eyes(marks, f"{label}_HP_Eyes", 20, 12)

    shading.tag_zones(hp_body, marks)
    accessories.tag_kind(hp_acc)
    skin = shading.skin_material(appearance, marks, seed)
    acc_mat = accessories.material(appearance, spec, f"{label}_Acc_HP")
    eye_cfg = spec["eye"]
    eye_mat = eyes_and_keratin.build_herbivore_eye_material(appearance, name=f"{label}_Eye", size=EYE_TEX_LODS[0],
                                                            **eye_cfg)
    hp_body.data.materials.append(skin)
    hp_acc.data.materials.append(acc_mat)
    hp_eyes.data.materials.append(eye_mat)
    gr_eyes.data.materials.append(eye_mat)

    body_w = weights.compute(cage, bones, marks)
    bm = bmesh.new()
    bm.from_mesh(gr_acc.data)
    bl = bm.verts.layers.int.get("cr_bone_id")
    acc_w = [[(acc_bones[v[bl]], 1.0)] for v in bm.verts]
    bm.free()
    _attach_vgroups(cage, body_w)
    _attach_vgroups(gr_acc, acc_w)
    _attach_vgroups(gr_eyes, [[("head", 1.0)] for _ in gr_eyes.data.vertices])
    acc_start_face = len(cage.data.polygons)
    acc_start_vert = len(cage.data.vertices)
    bpy.ops.object.select_all(action="DESELECT")
    cage.select_set(True)
    gr_acc.select_set(True)
    bpy.context.view_layer.objects.active = cage
    bpy.ops.object.join()
    cage.name = f"{label}_Body"

    gr_eyes.hide_render = True
    hp_eyes.hide_render = True
    _unwrap_gameready(cage, acc_start_face, marks["neck_split_y"], marks["tail_split_y"],
                      head_boost=spec.get("head_boost", 1.5))
    bake_cage = _build_bake_cage(cage, acc_start_vert, scale_hint=spec.get("bake_scale", length / 3.0))
    _, maps = _bake_body_maps(cage, [hp_body, hp_acc], bake_cage, mat_name=f"{label}_Skin",
                              ao_dist=0.05 * length, size=BODY_TEX_LOD0)
    gr_eyes.hide_render = False
    for obj in (hp_body, hp_acc, hp_eyes, bake_cage):
        bpy.data.objects.remove(obj, do_unlink=True)

    lower = []
    for lod in (1, 2):
        body = cage.copy()
        body.data = cage.data.copy()
        body.name = f"{label}_Body_LOD{lod}"
        bpy.context.collection.objects.link(body)
        segs, rings = (10, 6) if lod == 1 else (8, 5)
        eyes = _eyes(marks, f"{label}_Eyes_LOD{lod}", segs, rings)
        _attach_vgroups(eyes, [[("head", 1.0)] for _ in eyes.data.vertices])
        eyes.data.materials.append(eyes_and_keratin.build_herbivore_eye_material(
            appearance, name=f"{label}_Eye_LOD{lod}", size=EYE_TEX_LODS[lod], **eye_cfg))
        eye_tris = sum(max(1, len(p.vertices) - 2) for p in eyes.data.polygons)
        target = max(600, LOWER_LOD_TRIS[lod] - eye_tris)
        cur = sum(max(1, len(p.vertices) - 2) for p in body.data.polygons)
        if cur > target:
            mod = body.modifiers.new("Decimate", "DECIMATE")
            mod.ratio = max(0.05, min(1.0, target / cur))
            mod.use_collapse_triangulate = True
            bpy.context.view_layer.objects.active = body
            bpy.ops.object.modifier_apply(modifier=mod.name)
        mat = baking.runtime_material(_smaller_maps(maps, BODY_TEX_LOWER[lod], lod))
        mat.name = f"{label}_Skin_LOD{lod}"
        body.data.materials.clear()
        body.data.materials.append(mat)
        bpy.ops.object.select_all(action="DESELECT")
        body.select_set(True)
        eyes.select_set(True)
        bpy.context.view_layer.objects.active = body
        bpy.ops.object.join()
        body.name = f"{label}_LOD{lod}"
        _triangulate_clean(body)
        lower.append((lod, body))

    bpy.ops.object.select_all(action="DESELECT")
    cage.select_set(True)
    gr_eyes.select_set(True)
    bpy.context.view_layer.objects.active = cage
    bpy.ops.object.join()
    cage.name = f"{label}_LOD0"
    _triangulate_clean(cage)

    root = bpy.data.objects.new("asset_root", None)
    bpy.context.collection.objects.link(root)
    parents = family.parents(spec["skeleton"]["plan"], family_spec["tail"])
    armature = rigging.create(root, bones, parents, label)
    lods = [(0, cage), *lower]
    for _, mesh in lods:
        clean = _clean_weights(_extract_vgroups(mesh), parents)
        mesh.vertex_groups.clear()
        rigging.bind(mesh, armature, clean, parents, label)

    library = motion.Library(key, {**spec["skeleton"], "label": label}, family_spec, family.clips(key).values(),
                             family_spec["tail"])
    motion.bake(armature, bones, library)
    bpy.ops.outliner.orphans_purge(do_local_ids=True, do_linked_ids=True, do_recursive=True)
    source = os.environ.get("TBG_FAUNA_SOURCE")
    if source:
        Path(source).mkdir(parents=True, exist_ok=True)
        bpy.ops.wm.save_as_mainfile(filepath=str(Path(source) / f"{recipe['id']}_gameready.blend"), compress=True)
    if out_dir is not None:
        return common.export_lod_series(lods, out_dir)
    return {}


BUILDERS = {family.template_name(key): build for key in family.SPECIES}
