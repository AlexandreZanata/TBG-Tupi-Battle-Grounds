"""Parasaurolophus natural strikes: the crest-and-beak sweep and the low shove (30 Hz).

Attack: the neck rears and turns the head to the right, then sweeps it down and across
to the left so the beak and the crest swing through the target at the contact frame.
AttackLow: the shoulders drop and the head goes low and forward for prey near the
ground, then tosses up through it at contact. Both start and end at rest and key the
upper body only (the client keeps the locomotion legs and pelvis).
"""

from generators.herbivore_mount_family import strike_frames
from generators.quadruped.motion import ACROSS, UP, sample


def attack(library, pose, index, contact):
    # frame -> (neck_01, neck_02, head pitch, yaw, head roll, jaw, tail yaw)
    keys = (
        (0, (0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0)),
        (contact - 5, (-12.0, -8.0, -6.0, -26.0, 10.0, 8.0, 10.0)),
        (contact, (10.0, 6.0, 8.0, 28.0, -16.0, 2.0, -12.0)),
        (contact + 5, (7.0, 4.0, 5.0, 22.0, -10.0, 2.0, -9.0)),
        (strike_frames(contact), (0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0)),
    )
    neck_01, neck_02, head, yaw, roll, jaw, tail = sample(keys, index)
    library.reach(pose, neck_01, neck_02, head, yaw=yaw, roll=roll)
    pose.turn("spine_01", UP, yaw * 0.06)
    pose.turn("jaw", ACROSS, jaw)
    library.tail(pose, tail, lift=2.0)


def attack_low(library, pose, index, contact):
    # frame -> (spine_02, neck_01, neck_02, head pitch, jaw, tail lift)
    keys = (
        (0, (0.0, 0.0, 0.0, 0.0, 0.0, 0.0)),
        (contact - 6, (7.0, 24.0, 14.0, 12.0, 6.0, 8.0)),
        (contact, (4.0, 20.0, 4.0, -18.0, 2.0, -4.0)),
        (contact + 6, (2.0, 10.0, 2.0, -8.0, 1.0, -2.0)),
        (strike_frames(contact), (0.0, 0.0, 0.0, 0.0, 0.0, 0.0)),
    )
    spine, neck_01, neck_02, head, jaw, lift = sample(keys, index)
    library.reach(pose, neck_01, neck_02, head, spine=spine)
    pose.turn("spine_01", ACROSS, spine * 0.25)
    pose.turn("jaw", ACROSS, jaw)
    library.tail(pose, 0.0, lift=lift)


STRIKES = {"Attack": attack, "AttackLow": attack_low}
