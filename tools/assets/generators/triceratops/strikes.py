"""Triceratops natural strikes: the brow-horn thrust and the low horn hook (30 Hz).

Attack: the head drops so the brow horns level at the target, then the neck extends
and the head tosses up through it at the contact frame, horns leading. AttackLow: the
head goes low and turns to the right, then hooks up and across to the left through
prey near the ground. Both start and end at rest and key the upper body only (the
client keeps the locomotion legs and pelvis).
"""

from generators.herbivore_mount_family import strike_frames
from generators.quadruped.motion import ACROSS, UP, sample


def attack(library, pose, index, contact):
    # frame -> (spine_02, neck_01, neck_02, head pitch, tail lift)
    keys = (
        (0, (0.0, 0.0, 0.0, 0.0, 0.0)),
        (contact - 6, (5.0, 16.0, 8.0, 14.0, 6.0)),
        (contact, (1.0, -6.0, 10.0, -16.0, -4.0)),
        (contact + 6, (0.5, -3.0, 6.0, -9.0, -2.0)),
        (strike_frames(contact), (0.0, 0.0, 0.0, 0.0, 0.0)),
    )
    spine, neck_01, neck_02, head, lift = sample(keys, index)
    library.reach(pose, neck_01, neck_02, head, spine=spine)
    pose.turn("spine_01", ACROSS, spine * 0.2)
    library.tail(pose, 0.0, lift=lift)


def attack_low(library, pose, index, contact):
    # frame -> (spine_02, neck_01, neck_02, head pitch, yaw, head roll, tail yaw)
    keys = (
        (0, (0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0)),
        (contact - 6, (6.0, 22.0, 10.0, 12.0, -20.0, 12.0, 8.0)),
        (contact, (3.0, 14.0, 2.0, -18.0, 18.0, -16.0, -8.0)),
        (contact + 6, (1.5, 8.0, 1.0, -9.0, 12.0, -9.0, -5.0)),
        (strike_frames(contact), (0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0)),
    )
    spine, neck_01, neck_02, head, yaw, roll, tail = sample(keys, index)
    library.reach(pose, neck_01, neck_02, head, yaw=yaw, roll=roll, spine=spine)
    pose.turn("spine_01", UP, yaw * 0.05)
    library.tail(pose, tail, lift=3.0)


STRIKES = {"Attack": attack, "AttackLow": attack_low}
