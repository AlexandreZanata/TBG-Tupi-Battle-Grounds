"""Create a deform-only Game Rig at the sculpt's rest pose and bind the skin."""

import bpy
from mathutils import Vector


def create(root, bones, parents, label):
    """One deform-only armature named `rig` with the family's joint names and hierarchy."""
    armature = bpy.data.objects.new("rig", bpy.data.armatures.new(f"{label} Game Rig"))
    armature.parent = root
    bpy.context.collection.objects.link(armature)
    bpy.context.view_layer.objects.active = armature
    bpy.ops.object.mode_set(mode="EDIT")
    for name, parent in parents.items():
        bone = armature.data.edit_bones.new(name)
        bone.head, bone.tail = (Vector(point) for point in bones[name])
        if parent:
            bone.parent = armature.data.edit_bones[parent]
            bone.align_roll(Vector((1, 0, 0)))
    bpy.ops.object.mode_set(mode="OBJECT")
    return armature


def bind(body, armature, weights, parents, label):
    """Parent the skin to the rig and write the precomputed weights."""
    body.parent = armature
    modifier = body.modifiers.new(f"{label} Skin", "ARMATURE")
    modifier.object = armature
    groups = {name: body.vertex_groups.new(name=name) for name in parents if name != "root"}
    for index, influences in enumerate(weights):
        for name, weight in influences:
            groups[name].add([index], weight, "REPLACE")
