"""The 30 Hz mount clip set of the ridden ornithischians on the ADR-0042 clip library.

Idle, Walk, Run, Hit and Death come from the Prehistoric Wildlife library
(`generators.paleo.motion.Library`): planted-foot legs on the shared quadruped solver,
gait tracks that do not slide at the registry speeds, and reactions scaled by the
built hip height. Attack and AttackLow are the species' natural strikes, given as
`strikes` callables; they key the upper body only (`STRIKE_JOINTS`) so the client
layers them over locomotion with the feet untouched.
"""

import bpy
from mathutils import Quaternion, Vector

from generators import herbivore_mount_family as family
from generators.paleo import motion as paleo_motion
from generators.quadruped import motion as shared

GESTURE_SECONDS = {"Idle": 3.6, "Hit": 0.4, "Death": 1.7}


class MountLibrary(paleo_motion.Library):
    """The mount clip set of one form; `strikes` maps Attack and AttackLow to pose functions."""

    def __init__(self, spec, locomotion, contact, strikes):
        super().__init__("mount", spec, {"speeds": dict(locomotion), "contact": dict(contact)},
                         family.CLIPS.values(), family.TAIL_JOINTS)
        self.strikes = strikes

    def frames(self, hip_height):
        frames = super().frames(hip_height)
        for clip, seconds in GESTURE_SECONDS.items():
            frames[clip] = round(seconds * shared.FPS)
        for clip, contact in self.contact.items():
            frames[clip] = family.strike_frames(contact)
        return frames

    @staticmethod
    def reach(pose, neck_01, neck_02, head, yaw=0.0, roll=0.0, spine=0.0):
        """Pitch each neck joint separately (positive lowers), so the head can thrust forward."""
        pose.turn("spine_02", shared.ACROSS, spine)
        pose.turn("neck_01", shared.ACROSS, neck_01)
        pose.turn("neck_02", shared.ACROSS, neck_02)
        pose.turn("head", shared.ACROSS, head)
        pose.turn("spine_02", shared.UP, yaw * 0.15)
        pose.turn("neck_01", shared.UP, yaw * 0.35)
        pose.turn("neck_02", shared.UP, yaw * 0.30)
        pose.turn("head", shared.UP, yaw * 0.20)
        if roll:
            pose.turn("head", shared.FORWARD, roll)

    def pose(self, pose, clip, index, frames):
        if clip not in self.strikes:
            super().pose(pose, clip, index, frames)
            return
        for bone in pose.bones:
            bone.rotation_quaternion = Quaternion()
            bone.location = Vector()
        self.strikes[clip](self, pose, index, self.contact[clip])
        bpy.context.view_layer.update()
        for limb, side in self.limbs:
            pose.leg(limb, side, Vector(), 0.0, 0.0, max_lateral_deg=self.max_lateral_deg(limb))


def bake(armature, rest, library):
    """Bake every clip at 30 Hz; strikes key only the upper body and tail."""
    rest = {name: (tuple(head), tuple(tail)) for name, (head, tail) in rest.items()}
    keyed = {clip: set(family.STRIKE_JOINTS) for clip in library.strikes}
    shared.bake(armature, rest, 1.0, library.frames, library.pose, 1.0, paleo_motion.segments(library.plan),
                keyed=keyed)
