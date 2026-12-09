"""Frontier Fauna clip library: the shared paleo clips plus species attacks (ADR-0069).

Locomotion, gestures, reactions and the bite come from `generators.paleo.motion` (planted
feet, registry speeds). Species keep their own offence: proboscideans sweep and toss the
tusks, rhinoceroses hook the nasal horn upward, canids snap low and high, monitors bite
with a lateral head shake, and monitors walk with a sprawled lateral spine undulation.
"""

from math import sin, tau

import bpy
from mathutils import Vector

from generators.paleo import motion as paleo_motion
from generators.quadruped.motion import ACROSS, FORWARD, UP, sample

bake = paleo_motion.bake


class Library(paleo_motion.Library):
    def __init__(self, key, spec, family_spec, clip_names, tail_count):
        super().__init__(key, spec, family_spec, clip_names, tail_count)
        self.style = family_spec.get("style", "bite")
        self.sprawl = family_spec.get("sprawl", False)

    def max_lateral_deg(self, limb):
        if self.sprawl:
            return 18.0 if limb == "fore" else 14.0
        return super().max_lateral_deg(limb)

    def locomotion(self, pose, phase, frames, clip):
        feet = super().locomotion(pose, phase, frames, clip)
        if self.sprawl:
            beat = tau * phase
            amp = 7.0 if clip == "Walk" else 10.0
            pose.turn("pelvis", UP, amp * sin(beat))
            pose.turn("spine_01", UP, -amp * 0.8 * sin(beat))
            pose.turn("spine_02", UP, -amp * 0.6 * sin(beat))
            self.neck(pose, 0.0, yaw=amp * 0.9 * sin(beat))
            self.tail(pose, amp * 1.4 * sin(beat + 0.6), wave=1.4, phase=beat)
        return feet

    def tusk_sweep(self, pose, index, clip):
        """Head low and to one side through the windup, sweep across and toss up at contact."""
        contact = self.contact.get(clip, 12)
        keys = ((0, (0.0, 0.0, 0.0, 0.0)),
                (max(1, contact - 6), (-0.03, 14.0, 18.0, 2.0)),
                (contact, (0.06, -12.0, -22.0, -3.0)),
                (contact + 6, (0.03, -6.0, -8.0, -1.0)),
                (contact + max(12, round(contact * 1.1)), (0.0, 0.0, 0.0, 0.0)))
        drive, neck, yaw, lean = sample(keys, index)
        self.move(pose, Vector((0.0, -drive * pose.size, 0.0)))
        pose.turn("pelvis", ACROSS, lean)
        pose.turn("spine_02", UP, yaw * 0.15)
        self.neck(pose, neck, yaw=yaw, head_pitch=neck * 0.4, roll=-yaw * 0.25)
        pose.turn("jaw", ACROSS, 3.0)
        self.tail(pose, -yaw * 0.4, lift=6.0 * abs(yaw) / 22.0)
        return self.planted()

    def horn_toss(self, pose, index, clip):
        """Lower the horn through the windup, then hook it upward and forward at contact."""
        contact = self.contact.get(clip, 10)
        keys = ((0, (0.0, 0.0, 0.0)),
                (max(1, contact - 5), (-0.04, 22.0, 4.0)),
                (contact, (0.09, -18.0, -4.0)),
                (contact + 5, (0.05, -10.0, -2.0)),
                (contact + max(12, round(contact * 1.1)), (0.0, 0.0, 0.0)))
        drive, neck, lean = sample(keys, index)
        self.move(pose, Vector((0.0, -drive * pose.size, -0.02 * pose.size * max(0.0, neck) / 22.0)))
        pose.turn("pelvis", ACROSS, lean)
        self.neck(pose, neck, head_pitch=neck * 0.6)
        pose.turn("jaw", ACROSS, 2.0)
        self.tail(pose, 0.0, lift=8.0 * max(0.0, -neck) / 18.0)
        return self.planted()

    def shake_bite(self, pose, index, clip):
        """Monitor bite: lunge and close at contact, then a lateral shake to tear."""
        feet = self.bite(pose, index, clip)
        contact = self.contact.get(clip, 8)
        if index > contact:
            t = (index - contact) / max(12, round(contact * 1.1))
            shake = 16.0 * sin(tau * t * 2.0) * (1.0 - t)
            pose.turn("neck_02", UP, shake * 0.5)
            pose.turn("head", UP, shake * 0.5)
            pose.turn("head", FORWARD, shake * 0.4)
        return feet

    def pose(self, pose, clip, index, frames):
        if clip == "Attack" and self.style in ("tusk", "horn", "shake"):
            for bone in pose.bones:
                bone.rotation_quaternion.identity()
                bone.location = Vector()
            fn = {"tusk": self.tusk_sweep, "horn": self.horn_toss, "shake": self.shake_bite}[self.style]
            feet = fn(pose, index, clip)
            bpy.context.view_layer.update()
            for limb, side in self.limbs:
                offset, sole, toes = feet[(limb, side)]
                pose.leg(limb, side, offset, sole, toes, max_lateral_deg=self.max_lateral_deg(limb))
            return
        super().pose(pose, clip, index, frames)
