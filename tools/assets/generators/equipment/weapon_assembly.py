"""Assemble one articulated weapon LOD in Blender (ART-007, ART-008, ART-009, ART-015).

A weapon module supplies a spec: joints (name, parent, pivot), closed parts
bound to those joints, sockets and texture sizes per LOD. This module turns
it into the exported scene: `asset_root` > armature `weapon_rig` (bones point
up with zero roll, so every joint rests with an identity rotation in glTF
space) > one skinned mesh with one material, plus the socket empties.
"""

import os
from math import radians

import bmesh
import bpy
import numpy as np
from mathutils import Matrix, Vector

from generators.sculpt import bake as baking

from . import weapon_atlas

BONE_LENGTH = 0.03
AO_DISTANCE = 0.035
AO_SAMPLES = 48
AO_IN_COLOR = 0.42
AO_FLOOR = 0.22


def _srgb(linear):
    linear = np.clip(linear, 0.0, 1.0)
    return np.where(linear <= 0.0031308, linear * 12.92, 1.055 * np.power(linear, 1.0 / 2.4) - 0.055)


def _rgba(array):
    return np.concatenate((array, np.ones((*array.shape[:2], 1))), axis=-1)


def _armature(root, joints):
    rig = bpy.data.objects.new("weapon_rig", bpy.data.armatures.new("weapon_rig"))
    bpy.context.collection.objects.link(rig)
    rig.parent = root
    bpy.context.view_layer.objects.active = rig
    bpy.ops.object.mode_set(mode="EDIT")
    bones = {}
    for name, parent, head in joints:
        bone = rig.data.edit_bones.new(name)
        bone.head = Vector(head)
        bone.tail = Vector(head) + Vector((0.0, 0.0, BONE_LENGTH))
        bone.roll = 0.0
        if parent:
            bone.parent = bones[parent]
        bones[name] = bone
    bpy.ops.object.mode_set(mode="OBJECT")
    return rig


def _signed_volume(part):
    total = 0.0
    for indices, _, _ in part.faces:
        a = part.verts[indices[0]]
        for i in range(1, len(indices) - 1):
            b, c = part.verts[indices[i]], part.verts[indices[i + 1]]
            total += a.dot(b.cross(c)) / 6.0
    return total


def _mesh(name, parts, placements, size, joint_index):
    data = bmesh.new()
    uv_layer = data.loops.layers.uv.new("UVMap")
    deform = data.verts.layers.deform.verify()
    island_base = 0
    for part in parts:
        flip = _signed_volume(part) < 0.0
        verts = [data.verts.new(co) for co in part.verts]
        for vert, weights in zip(verts, part.weights):
            for joint, weight in weights.items():
                vert[deform][joint_index[joint]] = weight
        faces = []
        for indices, island, uvs in part.faces:
            if flip:
                indices, uvs = tuple(reversed(indices)), tuple(reversed(uvs))
            face = data.faces.new([verts[i] for i in indices])
            placement = placements[island_base + island]
            for loop, (u, v) in zip(face.loops, uvs):
                loop[uv_layer].uv = placement.uv(u, v, size)
            faces.append(face)
        island_base += len(part.islands)
        edges = {edge for face in faces for edge in face.edges}
        sharp = [edge for edge in edges
                 if edge.is_manifold and edge.calc_face_angle(0.0) > radians(part.sharp_deg)]
        bmesh.ops.split_edges(data, edges=sharp)
    bmesh.ops.triangulate(data, faces=list(data.faces), quad_method="BEAUTY", ngon_method="EAR_CLIP")
    mesh = bpy.data.meshes.new(name)
    data.to_mesh(mesh)
    data.free()
    for polygon in mesh.polygons:
        polygon.use_smooth = True
    return mesh


def _bake_occlusion(obj, material, size):
    image = baking.new_image("occlusion", size, "Non-Color")
    nodes = material.node_tree.nodes
    target = nodes.new("ShaderNodeTexImage")
    target.image = image
    nodes.active = target
    scene = bpy.context.scene
    scene.render.engine = "CYCLES"
    scene.cycles.device = "CPU"
    scene.cycles.samples = AO_SAMPLES
    scene.cycles.seed = 0
    if scene.world is None:
        scene.world = bpy.data.worlds.new("bake")
    scene.world.light_settings.distance = AO_DISTANCE
    bpy.ops.object.select_all(action="DESELECT")
    obj.select_set(True)
    bpy.context.view_layer.objects.active = obj
    bpy.ops.object.bake(type="AO", margin=4, use_selected_to_active=False)
    occlusion = baking.pixels(image)[..., 0].astype(np.float64)
    nodes.remove(target)
    bpy.data.images.remove(image)
    return np.clip(occlusion, 0.0, 1.0)


def _socket(name, spec, root, rig):
    empty = bpy.data.objects.new(name, None)
    bpy.context.collection.objects.link(empty)
    empty.rotation_mode = "QUATERNION"
    rotation = spec.get("rotation")
    matrix = Matrix.Translation(spec["location"])
    if rotation is not None:
        matrix = matrix @ rotation.to_matrix().to_4x4()
    if spec.get("parent"):
        empty.parent = rig
        empty.parent_type = "BONE"
        empty.parent_bone = spec["parent"]
        bpy.context.view_layer.update()
        empty.matrix_world = matrix
    else:
        empty.parent = root
        empty.location = spec["location"]
        empty.rotation_quaternion = rotation if rotation is not None else (1.0, 0.0, 0.0, 0.0)
    empty.scale = (1.0, 1.0, 1.0)


def build(spec, recipe, lod=0):
    """Build LOD `lod` of the weapon described by `spec` into the empty scene."""
    appearance = recipe["sections"]["appearance"]
    color_size, normal_size, orm_size = spec.TEXTURES[lod]
    if os.environ.get("TBG_WEAPON_DRAFT"):
        # ponytail: authoring-only knob for fast geometry and hand-fit iterations (small maps, same
        # geometry); the factory never sets it, so published files always carry the full maps.
        color_size, normal_size, orm_size = 256, 256, 64
    parts = spec.parts(lod)
    islands = [island for part in parts for island in part.islands]
    gutter = max(4, color_size // 128)
    density, placements = weapon_atlas.pack(islands, color_size, gutter)
    print(f"[weapon] {recipe['id']} lod{lod}: {len(parts)} parts, {len(islands)} islands, "
          f"{density:.0f} px/m at importance 1")
    if lod == 0 and hasattr(spec, "describe"):
        print(f"[weapon] {recipe['id']} motion: {spec.describe()}")

    root = bpy.data.objects.new("asset_root", None)
    bpy.context.collection.objects.link(root)
    joints = spec.joints()
    rig = _armature(root, joints)
    joint_index = {name: index for index, (name, _, _) in enumerate(joints)}
    mesh = _mesh(recipe["id"], parts, placements, color_size, joint_index)
    obj = bpy.data.objects.new(recipe["id"], mesh)
    bpy.context.collection.objects.link(obj)
    for name, _, _ in joints:
        obj.vertex_groups.new(name=name)

    color, normal, rough, metal = weapon_atlas.paint(placements, color_size, gutter, appearance, recipe["seed"])
    maps = {"color": baking.new_image("color", color_size, "sRGB"),
            "normal": baking.new_image("normal", normal_size, "Non-Color"),
            "orm": baking.new_image("orm", orm_size, "Non-Color")}
    material = baking.runtime_material(maps)
    material.name = spec.NAME
    mesh.materials.append(material)
    occlusion = _bake_occlusion(obj, material, orm_size)

    factor = color_size // orm_size
    ao_full = np.repeat(np.repeat(occlusion, factor, axis=0), factor, axis=1)
    ao_full = weapon_atlas._blur(ao_full)
    color = color * ((1.0 - AO_IN_COLOR) + AO_IN_COLOR * ao_full[..., None])
    orm = np.ones((orm_size, orm_size, 3))
    orm[..., 0] = AO_FLOOR + (1.0 - AO_FLOOR) * occlusion
    orm[..., 1] = weapon_atlas.downsample(rough[..., None], orm_size)[..., 0]
    orm[..., 2] = weapon_atlas.downsample(metal[..., None], orm_size)[..., 0]
    normal = weapon_atlas.renormalize(weapon_atlas.downsample(normal, normal_size))
    baking.store(maps["color"], _rgba(_srgb(color)))
    baking.store(maps["normal"], _rgba(normal))
    baking.store(maps["orm"], _rgba(orm))
    baking.pack(maps)

    obj.parent = rig
    obj.modifiers.new("Armature", "ARMATURE").object = rig
    for name, socket in spec.sockets().items():
        _socket(name, socket, root, rig)
    return obj
