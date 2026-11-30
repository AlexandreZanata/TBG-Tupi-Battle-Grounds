"""Create the `theropod_light_v1` Game Rig at the new rest pose and bind the skin."""

import bpy
from mathutils import Vector

from generators.theropod_family import PARENTS


def create(root, bones):
    """One deform-only armature with the family's joint names and hierarchy."""
    armature = bpy.data.objects.new("rig", bpy.data.armatures.new("Theropod Game Rig"))
    armature.parent = root
    bpy.context.collection.objects.link(armature)
    bpy.context.view_layer.objects.active = armature
    bpy.ops.object.mode_set(mode="EDIT")
    for name, parent in PARENTS.items():
        bone = armature.data.edit_bones.new(name)
        bone.head, bone.tail = (Vector(point) for point in bones[name])
        if parent:
            bone.parent = armature.data.edit_bones[parent]
            bone.align_roll(Vector((1, 0, 0)))
    bpy.ops.object.mode_set(mode="OBJECT")
    return armature


def bind(body, armature, weights):
    """Parent the skin to the rig and write the precomputed weights."""
    body.parent = armature
    modifier = body.modifiers.new("Theropod Skin", "ARMATURE")
    modifier.object = armature
    groups = {name: body.vertex_groups.new(name=name) for name in PARENTS if name != "root"}
    for index, influences in enumerate(weights):
        for name, weight in influences:
            groups[name].add([index], weight, "REPLACE")
