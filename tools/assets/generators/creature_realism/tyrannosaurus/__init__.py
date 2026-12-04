"""Build, skin and export an original 13 m Tyrannosaurus from its anatomical fields."""

from pathlib import Path

import bmesh
import bpy
import numpy as np
from mathutils import Matrix, Vector
from generators import theropod_colossal_family as family
from generators.sculpt import surface, skinning, rigging
from .. import common, contacts, titan_variants
from . import anatomy, details, motion
from .. import titan_hide as hide

SOURCE = (
    Path(__file__).resolve().parents[5] / "asset_source/creature_realism/tyrannosaurus"
)


def joined(objects):
    bpy.ops.object.select_all(action="DESELECT")
    for obj in objects:
        obj.select_set(True)
    bpy.context.view_layer.objects.active = objects[0]
    bpy.ops.object.join()
    return objects[0]


def smooth(obj):
    for poly in obj.data.polygons:
        poly.use_smooth = True
    return obj


def muscle_sculpt(obj):
    """Incise load-bearing flexion creases and a healed flank scar into the high-poly hide."""
    count = len(obj.data.vertices)
    pts = np.empty(count * 3, np.float32)
    nrm = np.empty_like(pts)
    obj.data.vertices.foreach_get("co", pts)
    obj.data.vertices.foreach_get("normal", nrm)
    pts = pts.reshape(-1, 3)
    nrm = nrm.reshape(-1, 3)
    x, y, z = pts.T
    flank = np.clip((np.abs(x) - 0.35) * 2, 0, 1)

    def envelope(cy, cz, ry, rz):
        return np.exp(-(((y - cy) / ry) ** 2) - ((z - cz) / rz) ** 2)

    neck = envelope(-2.72, 3.62, 0.76, 0.44)
    joints = envelope(-0.2, 2.16, 0.32, 0.25) + envelope(0.54, 1.0, 0.30, 0.25)
    scar = envelope(-1.0, 3.30, 0.39, 0.20) * np.exp(
        -(((z - 3.30 - 0.52 * (y + 1)) / 0.018) ** 2)
    )
    disp = (
        0.012 * np.sin(20 * y + 3 * z + 1.6 * np.sin(4 * z)) * neck
        + 0.010 * np.sin(37 * z + 2.3 * np.sin(5 * y)) * joints
        - 0.026 * scar
    ) * flank
    common.commit_vertex_positions(obj.data, pts + nrm * disp[:, None])


def cage(source, name, budget, mat):
    mesh = source.data.copy()
    obj = surface.link(name, mesh)
    surface.decimate(obj, budget)
    mesh = obj.data
    mesh.materials.clear()
    mesh.materials.append(mat)
    return smooth(obj)


def socket(arm, name, location):
    obj = bpy.data.objects.new(name, None)
    bpy.context.collection.objects.link(obj)
    obj.parent = arm
    obj.parent_type = "BONE"
    obj.parent_bone = "spine_01"
    bpy.context.view_layer.update()
    obj.matrix_world = Matrix.Translation(location)
    bpy.context.view_layer.update()
    loc, rot, _ = (obj.matrix_parent_inverse @ obj.matrix_basis).decompose()
    obj.matrix_parent_inverse = Matrix()
    obj.location = loc
    obj.rotation_mode = "QUATERNION"
    obj.rotation_quaternion = rot.normalized()
    obj.scale = (1, 1, 1)


def build(recipe, out_dir=None):
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.context.preferences.filepaths.save_version = 0
    scene = bpy.context.scene
    scene.unit_settings.system = "METRIC"
    scene.render.fps = 30
    SOURCE.mkdir(parents=True, exist_ok=True)
    bones, flesh, mandible = anatomy.make()
    for side in ("l", "r"):
        start, end = bones[f"eye_{side}"]
        bones[f"lid_{side}"] = (
            start + Vector((0, 0, 0.045)),
            end + Vector((0, 0, 0.045)),
        )
    appearance = recipe["sections"]["appearance"]
    mats = [
        hide.skin(appearance, seed=recipe["seed"]),
        hide.material("Dentin", (0.53, 0.43, 0.27), 0.40),
        hide.material("Ungual sheath", (0.074, 0.056, 0.037), 0.52),
        hide.material("Cornea", (0.050, 0.027, 0.012), 0.16),
        hide.material("Amber iris", (0.38, 0.18, 0.032), 0.22),
        hide.material("Pupil and naris", (0.016, 0.012, 0.009), 0.22),
        hide.material("Tongue", (0.24, 0.066, 0.063), 0.44),
    ]
    hp = smooth(
        surface.link(
            "Axial and appendicular sculpt",
            surface.field_mesh("Tyrannosaur sculpt", flesh, 0.028),
        )
    )
    lower = smooth(
        surface.link(
            "Mandibular sculpt",
            surface.field_mesh("Mandibular sculpt", mandible, 0.018),
        )
    )
    muscle_sculpt(hp)
    for obj in (hp, lower):
        obj.data.materials.append(mats[0])
    detail, _ = details.build(0, mats, bones, family)
    bpy.ops.wm.save_as_mainfile(
        filepath=str(SOURCE / "tyrannosaurus_highpoly.blend"), compress=True
    )
    bpy.data.objects.remove(detail, do_unlink=True)
    for obj in (hp, lower):
        obj.hide_render = True
        obj.hide_set(True)
    ground = min(v.co.z for v in hp.data.vertices)
    scale = recipe["sections"]["anatomy"]["length_m"] / 13.13
    transform = Matrix.Scale(scale, 4) @ Matrix.Translation((0, 0, -ground))
    lods = []
    for i, (budget, jaw_budget, res) in enumerate(
        ((5950, 520, 1024), (2750, 260, 512), (1120, 145, 256), (370, 65, 128))
    ):
        torso = cage(hp, f"Tyrannosaurus_LOD{i}", budget, mats[0])
        jaw = cage(lower, "Mandible", jaw_budget, mats[0])
        face, face_weights = details.build(i, mats, bones, family)
        coords = np.array([v.co[:] for v in torso.data.vertices])
        weights = skinning.skin(coords, flesh, bones)
        jaw_weights = [[("jaw", 1.0)] for v in jaw.data.vertices]
        # Bind each shell before joining. Blender remaps named vertex groups while combining objects.
        for obj, rows in ((torso, weights), (jaw, jaw_weights), (face, face_weights)):
            names = sorted({name for influences in rows for name, _ in influences})
            groups = {name: obj.vertex_groups.new(name=name) for name in names}
            for vi, influences in enumerate(rows):
                for name, wt in influences:
                    groups[name].add([vi], wt, "REPLACE")
        mesh = joined([torso, jaw, face])
        hide.unwrap(mesh, -3.32)
        common.finalize_game_mesh(mesh)
        baked = hide.bake(
            mesh, res, SOURCE / "tyrannosaurus_rex_height.png" if i == 0 else None
        )
        mesh.data.materials.clear()
        mesh.data.materials.append(baked)
        for poly in mesh.data.polygons:
            poly.material_index = 0
        mesh.data.transform(transform)
        mesh.hide_render = True
        mesh.hide_set(True)
        lods.append((i, mesh))
    for obj in (hp, lower):
        bpy.data.objects.remove(obj, do_unlink=True)
    root = bpy.data.objects.new("asset_root", None)
    bpy.context.collection.objects.link(root)
    bones = {
        n: (transform @ a, transform @ b) if n != "root" else (a, b)
        for n, (a, b) in bones.items()
    }
    arm = rigging.create(root, bones, family.PARENTS, "Tyrannosaurus")
    for i, mesh in lods:
        mesh.parent = arm
        mod = mesh.modifiers.new("Tyrannosaurus Skin", "ARMATURE")
        mod.object = arm
    for name in family.SOCKETS:
        socket(arm, f"socket_{name}", transform @ Vector((0, -0.23, 4.21)))
    motion.bake(arm, bones)
    contacts.publish(recipe["id"], out_dir)
    for i, mesh in lods:
        mesh.hide_set(False)
        mesh.hide_render = False
    bpy.ops.outliner.orphans_purge(
        do_local_ids=True, do_linked_ids=True, do_recursive=True
    )
    bpy.ops.wm.save_as_mainfile(
        filepath=str(SOURCE / "tyrannosaurus_canonical_gameready.blend"), compress=True
    )
    titan_variants.export(recipe["id"], lods, out_dir)
    return common.export_lod_series(lods, out_dir)
