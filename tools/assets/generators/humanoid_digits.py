"""The `humanoid_v2` hand: digit chains, finger joints and their anatomical axes (ART-004 v2, ART-015).

One table drives the sculpted hand (`humanoid/survivor/hands.py`), the joints of the rig (`humanoid/skeleton.py`), the
finger poses of the clips (`humanoid/hand_poses.py`) and the client's runtime finger posing
(`assets/presentation/hands.json`), so a joint always sits inside the knuckle it bends.

Local hand space: `u` from the wrist toward the fingertips, `v` across the palm (negative on the thumb
side for both hands) and `w` toward the back of the hand. The left hand is authored; the right hand is
its mirror image. Pure Python, so the client data can be regenerated without Blender.
"""

from math import cos, radians, sin, sqrt

FINGER_NAMES = ("index", "middle", "ring", "pinky")
# Finger chains: knuckle (u, v), phalanx lengths, radius scale, spread and rest flexion in degrees.
FINGERS = (
    # u_mcp   v_mcp   lengths                  scale  spread  mcp   pip   dip
    (0.0880, -0.0260, (0.0400, 0.0235, 0.0195), 1.000, -6.0, 6.0, 15.0, 9.0),
    (0.0905, -0.0062, (0.0445, 0.0270, 0.0205), 1.040, -1.0, 9.0, 20.0, 11.0),
    (0.0870, 0.0132, (0.0410, 0.0260, 0.0200), 0.970, 4.5, 13.0, 24.0, 13.0),
    (0.0800, 0.0305, (0.0320, 0.0195, 0.0180), 0.840, 10.0, 17.0, 27.0, 14.0),
)
# Joint radii along a finger (knuckle, middle joint, end joint, tip), as (across, toward the back).
FINGER_RADII = ((0.0100, 0.0092), (0.0088, 0.0080), (0.0076, 0.0067), (0.0064, 0.0054))
# Thumb joints: carpometacarpal, metacarpophalangeal, interphalangeal, tip.
THUMB_CHAIN = ((0.0100, -0.0150, -0.0120), (0.0470, -0.0380, -0.0245), (0.0740, -0.0495, -0.0305),
               (0.0980, -0.0550, -0.0335))
THUMB_RADII = ((0.0175, 0.0150), (0.0112, 0.0100), (0.0100, 0.0088), (0.0082, 0.0068))
# The thumbnail faces outward and slightly back, roughly a quarter turn from the fingernails.
NAIL_SIDE = (0.10, -0.80, 0.58)
# The palm frame origin (ART-015): the hollow of the palmar skin between the thenar and hypothenar pads.
PALM_CENTER = (0.0520, 0.0030, -0.0135)
DIGITS = ("thumb",) + FINGER_NAMES
# Wrist to knuckle line of the reference adult (`skeleton.ARM`), the length a variation's hand scales from.
HAND_LENGTH_M = 0.085


def _norm(a):
    length = sqrt(sum(x * x for x in a))
    return tuple(x / length for x in a)


def _add(a, b, k=1.0):
    return tuple(x + k * y for x, y in zip(a, b))


def _cross(a, b):
    return (a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0])


def rotate(vector, axis, degrees):
    """Rodrigues rotation of `vector` about the unit `axis` (right-handed)."""
    axis = _norm(axis)
    c, s = cos(radians(degrees)), sin(radians(degrees))
    dot = sum(x * y for x, y in zip(vector, axis))
    cross = _cross(axis, vector)
    return tuple(v * c + k * s + a * dot * (1.0 - c) for v, k, a in zip(vector, cross, axis))


def finger_chain(index):
    """Joint positions (knuckle, middle, end, tip) and phalanx directions of one finger at rest."""
    u_mcp, v_mcp, lengths, _scale, spread, mcp, pip, dip = FINGERS[index]
    direction = rotate((1.0, 0.0, 0.0), (0.0, 0.0, 1.0), spread)
    points, directions = [(u_mcp, v_mcp, -0.0010)], []
    for length, flex in zip(lengths, (mcp, pip, dip)):
        direction = rotate(direction, (0.0, 1.0, 0.0), flex)
        directions.append(direction)
        points.append(_add(points[-1], direction, length))
    return points, directions


def thumb_chain():
    points = [tuple(point) for point in THUMB_CHAIN]
    directions = [_norm(_add(b, a, -1.0)) for a, b in zip(points, points[1:])]
    return points, directions


def chain(digit):
    return thumb_chain() if digit == "thumb" else finger_chain(FINGER_NAMES.index(digit))


def bone_names(side):
    return [f"{digit}_{joint:02d}_{side}" for digit in DIGITS for joint in (1, 2, 3)]


def parents(side):
    """Parent of every digit joint: the hand, then the previous phalanx."""
    result = {}
    for digit in DIGITS:
        result[f"{digit}_01_{side}"] = f"hand_{side}"
        result[f"{digit}_02_{side}"] = f"{digit}_01_{side}"
        result[f"{digit}_03_{side}"] = f"{digit}_02_{side}"
    return result


def local_bones():
    """Head and tail of every digit joint of the left hand in local hand space."""
    result = {}
    for digit in DIGITS:
        points, _ = chain(digit)
        for joint in range(3):
            result[f"{digit}_{joint + 1:02d}"] = (points[joint], points[joint + 1])
    return result


def flexion_axis(digit, joint):
    """Local axis about which a positive angle flexes this joint toward the palm (left hand)."""
    if digit == "thumb":
        _, directions = thumb_chain()
        # A positive turn about n x d moves the thumb toward its pad.
        return _norm(_cross(_norm(NAIL_SIDE), directions[joint]))
    spread = FINGERS[FINGER_NAMES.index(digit)][4]
    # The finger flexes about the palm's width axis turned by its own spread.
    return _norm(rotate((0.0, 1.0, 0.0), (0.0, 0.0, 1.0), spread))


def secondary_axis(digit):
    """Second axis of the knuckle: finger spread about the back of the hand, thumb opposition about `u`.

    A positive spread fans a finger toward the little finger; a positive opposition swings the thumb
    in front of the palm.
    """
    if digit == "thumb":
        return (1.0, 0.0, 0.0)
    return (0.0, 0.0, 1.0)


def rest_flexion(digit):
    """Authored rest flexion (degrees) of each finger joint, measured from a straight digit."""
    if digit == "thumb":
        return (0.0, 0.0, 0.0)
    _u, _v, _lengths, _scale, _spread, mcp, pip, dip = FINGERS[FINGER_NAMES.index(digit)]
    return (mcp, pip, dip)


def frame(s):
    """Unit axes (u, v, w) of the hand in Blender armature space; `s` is +1 left, -1 right."""
    return ((s * 0.7071067811865476, 0.0, -0.7071067811865476), (0.0, 1.0, 0.0),
            (s * 0.7071067811865476, 0.0, 0.7071067811865476))


def to_world(local, s, origin=(0.0, 0.0, 0.0)):
    u, v, w = frame(s)
    return tuple(o + u[i] * local[0] + v[i] * local[1] + w[i] * local[2] for i, o in enumerate(origin))


def axis_to_world(local, s):
    """A local rotation axis in Blender armature space; mirrored hands also turn the other way.

    The returned axis already absorbs the mirror's sign, so the same positive angle flexes both hands.
    """
    world = to_world(local, s)
    return world if s > 0 else tuple(-x for x in world)


def palm_frame(s, wrist):
    """Palm socket in Blender space: origin and (x, y, z) object axes giving the ART-015 glTF palm frame.

    glTF +Y (out of the palm) is Blender local +Z, glTF +Z (along the fingers) is Blender local -Y.
    """
    origin = to_world(PALM_CENTER, s, wrist)
    u, _v, w = frame(s)
    normal = tuple(-x for x in w)  # out of the palm
    along = u
    x_axis = _norm(_cross(normal, along))
    return origin, (x_axis, tuple(-x for x in along), normal)
