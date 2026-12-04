"""Named hand poses of the `humanoid_v2` hand (ART-004 0.2.0, ART-015), importable without Blender.

A pose gives, per digit, the knuckle's second angle and the flexion of its three joints in degrees:

- fingers: `(spread, mcp, pip, dip)`, where `spread` fans the finger toward the little finger relative to
  its authored rest and the flexions are measured from a straight finger (the rest hand is already
  curled by `humanoid_digits.FINGERS`);
- thumb: `(opposition, cmc, mp, ip)`, all relative to the authored rest thumb.

The same table bakes the finger channels of the clips (`humanoid/motion.py`) and is exported for the
client's runtime posing (`assets/presentation/hands.json`), so a clip and a live grip agree. Grip poses
for a specific weapon start from a family here and are tightened against the weapon's own grip by
`tools/assets/previews/hand_contact.py`.
"""

from generators import humanoid_digits as digits

# Natural joint limits (degrees) for posing and runtime clamps: (min, max) per joint index.
FINGER_LIMITS = ((-20.0, 90.0), (0.0, 105.0), (0.0, 80.0))
THUMB_LIMITS = ((-25.0, 60.0), (-15.0, 45.0), (-10.0, 60.0), (-15.0, 80.0))
SPREAD_LIMIT = 20.0

POSES = {
    # At rest the fingers cascade: each one a little more curled than the one before it.
    "RelaxedHand": {
        "index": (0.0, 8.0, 18.0, 12.0), "middle": (0.0, 12.0, 24.0, 14.0), "ring": (0.0, 16.0, 28.0, 16.0),
        "pinky": (0.0, 20.0, 32.0, 18.0), "thumb": (8.0, 4.0, 8.0, 8.0),
    },
    "OpenHand": {
        "index": (-3.0, 2.0, 4.0, 2.0), "middle": (0.0, 2.0, 4.0, 2.0), "ring": (3.0, 3.0, 5.0, 3.0),
        "pinky": (6.0, 4.0, 6.0, 4.0), "thumb": (-12.0, -6.0, 0.0, 0.0),
    },
    # A power grip around a ~30 mm handle; the thumb closes over the index and middle.
    "ClosedGrip": {
        "index": (1.0, 60.0, 82.0, 42.0), "middle": (0.0, 64.0, 88.0, 46.0), "ring": (-1.0, 68.0, 90.0, 48.0),
        "pinky": (-3.0, 72.0, 92.0, 48.0), "thumb": (42.0, 18.0, 34.0, 26.0),
    },
    "Fist": {
        "index": (2.0, 84.0, 100.0, 66.0), "middle": (0.0, 86.0, 102.0, 68.0), "ring": (-2.0, 88.0, 102.0, 68.0),
        "pinky": (-4.0, 88.0, 100.0, 66.0), "thumb": (46.0, 24.0, 48.0, 40.0),
    },
    # Pistol and stock wrist grip: three fingers around the grip, the index along the frame toward the trigger.
    "SidearmGrip": {
        "index": (-2.0, 26.0, 42.0, 16.0), "middle": (0.0, 70.0, 88.0, 44.0), "ring": (-1.0, 74.0, 90.0, 47.0),
        "pinky": (-3.0, 78.0, 92.0, 48.0), "thumb": (38.0, 14.0, 26.0, 18.0),
    },
    "TriggerPull": {
        "index": (-2.0, 36.0, 58.0, 30.0), "middle": (0.0, 70.0, 88.0, 44.0), "ring": (-1.0, 74.0, 90.0, 47.0),
        "pinky": (-3.0, 78.0, 92.0, 48.0), "thumb": (38.0, 14.0, 26.0, 18.0),
    },
    # Support hand cradling a forend from below; the fingers wrap the far side, the thumb the near side.
    "LongWeaponSupport": {
        "index": (0.0, 34.0, 50.0, 24.0), "middle": (0.0, 38.0, 54.0, 27.0), "ring": (1.0, 42.0, 57.0, 29.0),
        "pinky": (2.0, 46.0, 60.0, 30.0), "thumb": (28.0, 8.0, 14.0, 10.0),
    },
    "CrossbowSupport": {
        "index": (0.0, 42.0, 58.0, 28.0), "middle": (0.0, 46.0, 62.0, 31.0), "ring": (1.0, 50.0, 65.0, 33.0),
        "pinky": (2.0, 54.0, 68.0, 34.0), "thumb": (32.0, 10.0, 18.0, 12.0),
    },
    # The bow hand pushes the riser into the thenar pad; the fingers close lightly so the bow can pivot.
    "BowGrip": {
        "index": (2.0, 52.0, 62.0, 28.0), "middle": (0.0, 58.0, 72.0, 34.0), "ring": (-1.0, 62.0, 78.0, 37.0),
        "pinky": (-3.0, 66.0, 80.0, 38.0), "thumb": (36.0, 16.0, 22.0, 14.0),
    },
    # Three-finger draw: index above the nock, middle and ring below, hooked at the end joints.
    "BowStringGrip": {
        "index": (-1.0, 12.0, 68.0, 44.0), "middle": (0.0, 10.0, 72.0, 47.0), "ring": (1.0, 14.0, 74.0, 49.0),
        "pinky": (3.0, 42.0, 70.0, 40.0), "thumb": (34.0, 20.0, 30.0, 30.0),
    },
    # The string hand just after the loose: the fingers spring open as the string leaves them.
    "BowRelease": {
        "index": (-2.0, 6.0, 20.0, 10.0), "middle": (0.0, 6.0, 22.0, 12.0), "ring": (2.0, 8.0, 24.0, 12.0),
        "pinky": (5.0, 20.0, 34.0, 18.0), "thumb": (24.0, 12.0, 16.0, 14.0),
    },
    # Thumb and index pinch a small part (arrow, bolt, ramrod, cap) while the other fingers stay out of the way.
    "ReloadInteraction": {
        "index": (-1.0, 44.0, 48.0, 22.0), "middle": (0.0, 54.0, 70.0, 34.0), "ring": (1.0, 64.0, 80.0, 40.0),
        "pinky": (2.0, 70.0, 86.0, 42.0), "thumb": (54.0, 18.0, 22.0, 14.0),
    },
    "ObjectPickup": {
        "index": (-1.0, 40.0, 44.0, 20.0), "middle": (0.0, 44.0, 50.0, 24.0), "ring": (1.0, 54.0, 64.0, 30.0),
        "pinky": (3.0, 60.0, 70.0, 32.0), "thumb": (50.0, 16.0, 20.0, 14.0),
    },
    # Reins or saddle horn: a loose fist with the thumb on top.
    "SaddleGrip": {
        "index": (1.0, 54.0, 76.0, 40.0), "middle": (0.0, 58.0, 80.0, 42.0), "ring": (-1.0, 62.0, 82.0, 44.0),
        "pinky": (-3.0, 66.0, 84.0, 44.0), "thumb": (30.0, 14.0, 24.0, 20.0),
    },
    # A flat hand pressing on a surface (pushing the ramrod, closing a pan, steadying a part).
    "PalmPress": {
        "index": (-2.0, 4.0, 10.0, 6.0), "middle": (0.0, 4.0, 12.0, 6.0), "ring": (2.0, 6.0, 14.0, 8.0),
        "pinky": (4.0, 8.0, 16.0, 10.0), "thumb": (-4.0, -2.0, 4.0, 4.0),
    },
}


def blend(a, b, t):
    """Per-joint linear mix of two poses (angles are small enough that degrees mix linearly)."""
    return {digit: tuple(x + (y - x) * t for x, y in zip(a[digit], b[digit])) for digit in digits.DIGITS}


def clamp(pose):
    """Keep every joint inside its natural range."""
    result = {}
    for digit, (second, *flex) in pose.items():
        if digit == "thumb":
            values = [second] + flex
            result[digit] = tuple(min(hi, max(lo, v)) for v, (lo, hi) in zip(values, THUMB_LIMITS))
        else:
            spread = min(SPREAD_LIMIT, max(-SPREAD_LIMIT, second))
            result[digit] = (spread,) + tuple(min(hi, max(lo, v)) for v, (lo, hi) in zip(flex, FINGER_LIMITS))
    return result


def deltas(pose):
    """Per joint `(digit, joint 0..2, flexion delta from rest)` and per digit `(digit, second angle)`."""
    joints, seconds = [], []
    for digit in digits.DIGITS:
        second, *flex = pose[digit]
        rest = digits.rest_flexion(digit)
        seconds.append((digit, second))
        for joint in range(3):
            joints.append((digit, joint, flex[joint] - rest[joint]))
    return joints, seconds


def curl_pose(curl):
    """The clips' single `curl` channel (0 open-relaxed, 1 a closed grip) as a named-pose blend."""
    curl = min(1.0, max(0.0, curl))
    return blend(POSES["RelaxedHand"], POSES["ClosedGrip"], curl)
