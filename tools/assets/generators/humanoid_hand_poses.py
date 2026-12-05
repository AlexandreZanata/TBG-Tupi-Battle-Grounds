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
    # ART-015 V2 contact-closure grips, fitted on `human_base` by `tools/assets/previews/hand_contact.py
    # --close` against the weapon each names (every digit closed joint by joint until it touched the
    # stock, the distal joint coupled to the middle one); re-fit when that weapon's grip changes.
    # Straight stock wrist (musket and crossbow), the palm on the right flank 6 cm behind the guard and the
    # fingers 31 degrees below the bore (the steepest wrap a level aim reaches inside the wrist's twist
    # range): middle, ring and pinky wrap under the wrist, the index lies straight along the flank toward
    # the guard, the thumb lies over the comb.
    "StockWristGrip": {
        "index": (-2.0, 7.0, 10.0, 19.5), "middle": (0.0, 62.0, 76.0, 44.0), "ring": (-1.0, 58.0, 71.0, 41.5),
        "pinky": (-3.0, 54.0, 66.0, 39.0), "thumb": (38.0, -6.0, 0.0, 35.0),
    },
    # The same wrist grip at the shot: the index closes until its pad presses the guard (re-fitted with the
    # other digits held). ponytail: the long-gun trigger blade sits 10.5 cm ahead of the asset's trigger
    # palm (long_gun.py trigger_y), beyond this hand's reach from a strain-free wrist; moving trigger_y and
    # the guard bow back in the generator lets this pose close on the blade itself.
    "StockWristTrigger": {
        "index": (-2.0, 10.0, 12.0, 21.0), "middle": (0.0, 62.0, 76.0, 44.0), "ring": (-1.0, 58.0, 71.0, 41.5),
        "pinky": (-3.0, 54.0, 66.0, 39.0), "thumb": (38.0, -6.0, 0.0, 35.0),
    },
    # Musket forend in the open palm: the thumb straight along the near side, the index pointing forward,
    # the other fingers curled up the far side.
    "ForendCradle": {
        "index": (0.0, 12.0, 16.0, 9.0), "middle": (0.0, 32.0, 70.0, 40.5), "ring": (1.0, 53.0, 65.0, 38.0),
        "pinky": (2.0, 54.0, 66.0, 39.0), "thumb": (28.0, -6.0, 0.0, 0.0),
    },
    # Crossbow stock ahead of the lock: a deeper stock, so the fingers wrap further up its far side.
    "CrossbowCradle": {
        "index": (0.0, 17.0, 22.0, 28.5), "middle": (0.0, 52.0, 70.0, 40.5), "ring": (1.0, 58.0, 71.0, 41.5),
        "pinky": (2.0, 64.0, 78.0, 46.0), "thumb": (32.0, -6.0, 0.0, 0.0),
    },
    # Musket barrel held upright while loading (support hand): a hammer grip from the flank, the fingers
    # round the front of the barrel and the thumb along it toward the muzzle (fitted at 0.80 m along it).
    "BarrelWrap": {
        "index": (-2.0, 57.0, 70.0, 40.5), "middle": (0.0, 62.0, 76.0, 44.0), "ring": (-1.0, 63.0, 77.0, 45.0),
        "pinky": (-3.0, 64.0, 78.0, 46.0), "thumb": (-10.0, -3.0, 4.0, 5.0),
    },
    # Blunderbuss forend in the open palm: a deeper forend than the musket's, so the middle finger
    # stays straighter along its side (fitted at 0.36 m along the bacamarte).
    "BlunderbussCradle": {
        "index": (0.0, 12.0, 16.0, 16.0), "middle": (0.0, 27.0, 64.0, 37.0), "ring": (1.0, 48.0, 59.0, 34.5),
        "pinky": (2.0, 54.0, 66.0, 39.0), "thumb": (28.0, -6.0, 0.0, 0.0),
    },
    # Twin-barrel pistol fore-end on the support palm, under the barrels ahead of the hinge.
    "PistolForeEndCradle": {
        "index": (0.0, 17.0, 22.0, 12.5), "middle": (0.0, 42.0, 52.0, 51.0), "ring": (1.0, 58.0, 71.0, 41.5),
        "pinky": (2.0, 54.0, 66.0, 39.0), "thumb": (28.0, -6.0, 0.0, 0.0),
    },
    # Longbow handle (arco-longo-ipe, arco-explorador): the handle across the palm, every finger closed round it.
    "BowHandleGrip": {
        "index": (2.0, 42.0, 88.0, 51.0), "middle": (0.0, 62.0, 88.0, 51.0), "ring": (-1.0, 63.0, 83.0, 48.5),
        "pinky": (-3.0, 54.0, 72.0, 42.5), "thumb": (36.0, 3.0, 12.0, 47.0),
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
