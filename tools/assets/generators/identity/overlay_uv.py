"""The `TEXCOORD_1` overlay space of the canonical human (ART-016) and its inverse for authoring layers.

Coordinates are glTF UVs (v grows downward, like the layer image rows). The top half holds the head and
neck on a cylinder about the skull's vertical axis; its angle is stretched toward the face so the face
keeps about 0.4 mm per texel on a 1024-texel layer while the hair-covered back of the head gets less.
The bottom half holds both arms (shoulder to fingertips, each a cylinder about the A-pose arm line) and
the torso from the hips to the neck base. Legs, feet, garments, nails and eyes sample one reserved
texel that no layer paints.

Every function works in reference space: Blender metres of the 1.75 m canonical before grounding
(`z_ref = z + ground`), front toward -Y and the body's left toward +X.
"""

import numpy as np

LAYER_SIZE = 1024
# Head chart: the skull axis (as `survivor.head.face_uv`) and the height bands of its rows.
HEAD_AXIS_Y = 0.004
HEAD_TOP_Z, HEAD_FACE_Z, HEAD_LOW_Z = 1.765, 1.50, 1.40
HEAD_FACE_ROWS = 400
# u = 0.5 + h(theta / pi) / 2 with h(t) = A t + B t^3: steeper in front (h'(0) = A), flatter behind.
FRONT_GAIN = 1.35
# Arm charts: A-pose shoulder, the arm line and its length to the fingertips (skeleton.ARM, left side).
SHOULDER = np.array((0.185, 0.015, 1.415))
ARM_AXIS = np.array((np.cos(np.radians(45.0)), 0.0, -np.sin(np.radians(45.0))))
ARM_LENGTH = 0.71
# Torso chart: from the hips to the neck base around the trunk's vertical axis.
TORSO_AXIS_Y = 0.012
TORSO_TOP_Z, TORSO_LOW_Z = 1.50, 0.95
DEAD_ROWS = 8
DEAD = (0.75, 1.0 - 0.5 * DEAD_ROWS / LAYER_SIZE)


def _h(t):
    b = 1.0 - FRONT_GAIN
    return FRONT_GAIN * t + b * t ** 3


def _h_inverse(value):
    """Invert the monotonic cubic by Newton steps (|value| <= 1)."""
    t = np.asarray(value, dtype=float).copy()
    for _ in range(12):
        f = _h(t) - value
        slope = FRONT_GAIN + 3 * (1.0 - FRONT_GAIN) * t ** 2
        t = np.clip(t - f / slope, -1.0, 1.0)
    return t


def head_angle(x, y):
    return np.arctan2(x, HEAD_AXIS_Y - y)


def head_uv(theta, z_ref):
    u = 0.5 + 0.5 * _h(theta / np.pi)
    face = (HEAD_TOP_Z - np.clip(z_ref, HEAD_FACE_Z, HEAD_TOP_Z)) / (HEAD_TOP_Z - HEAD_FACE_Z) * HEAD_FACE_ROWS
    neck = (HEAD_FACE_Z - np.clip(z_ref, HEAD_LOW_Z, HEAD_FACE_Z)) / (HEAD_FACE_Z - HEAD_LOW_Z)
    rows = face + neck * (LAYER_SIZE / 2 - HEAD_FACE_ROWS)
    return u, rows / LAYER_SIZE


def head_texels(size=LAYER_SIZE):
    """(theta, z_ref) at the centre of every texel of the top half, shape (size / 2, size)."""
    columns = (np.arange(size) + 0.5) / size
    rows = (np.arange(size // 2) + 0.5) * LAYER_SIZE / size
    theta = np.pi * _h_inverse(2 * columns - 1)
    face = HEAD_TOP_Z - rows / HEAD_FACE_ROWS * (HEAD_TOP_Z - HEAD_FACE_Z)
    neck = HEAD_FACE_Z - (rows - HEAD_FACE_ROWS) / (LAYER_SIZE / 2 - HEAD_FACE_ROWS) * (HEAD_FACE_Z - HEAD_LOW_Z)
    z = np.where(rows <= HEAD_FACE_ROWS, face, neck)
    return np.meshgrid(theta, z)


def _arm_frame():
    front = np.array((0.0, -1.0, 0.0))
    front = front - ARM_AXIS * front.dot(ARM_AXIS)
    front /= np.linalg.norm(front)
    under = np.cross(ARM_AXIS, front)
    return front, under


def arm_coordinates(points):
    """(phi, s) of left-side reference points; mirror right-side points across X first.

    `s` runs 0 at the shoulder to 1 at the fingertips; `phi` is 0 on the front of the arm, +pi/2 on its
    underside and +-pi on its back, where the chart's seam lies."""
    front, under = _arm_frame()
    offset = np.asarray(points) - SHOULDER
    s = offset @ ARM_AXIS / ARM_LENGTH
    radial = offset - np.outer(offset @ ARM_AXIS, ARM_AXIS)
    return np.arctan2(radial @ under, radial @ front), s


def arm_uv(phi, s, side):
    """`side` is +1 for the left arm (first quarter) and -1 for the right arm (second quarter)."""
    u = (0.5 + phi / (2 * np.pi)) * 0.25 + (0.0 if side > 0 else 0.25)
    v = 0.5 + 0.5 * np.clip(s, 0.0, 1.0) * (1 - 1e-6)
    return u, v


def arm_texels(size=LAYER_SIZE):
    """(phi, s) at the centre of every texel of one arm quarter, shape (size / 2, size / 4)."""
    columns = (np.arange(size // 4) + 0.5) / (size // 4)
    rows = (np.arange(size // 2) + 0.5) / (size // 2)
    return np.meshgrid((columns - 0.5) * 2 * np.pi, rows)


def arm_point(phi, s, radius):
    """Left-side reference point at (phi, s) at `radius` from the arm line, for authoring checks."""
    front, under = _arm_frame()
    return (SHOULDER + np.multiply.outer(s * ARM_LENGTH, ARM_AXIS)
            + np.multiply.outer(radius * np.cos(phi), front) + np.multiply.outer(radius * np.sin(phi), under))


def torso_angle(x, y):
    return np.arctan2(x, -(y - TORSO_AXIS_Y))


def torso_uv(theta, z_ref):
    u = 0.5 + 0.5 * (0.5 + 0.5 * theta / np.pi)
    span = (LAYER_SIZE / 2 - DEAD_ROWS) / LAYER_SIZE
    v = 0.5 + span * (TORSO_TOP_Z - np.clip(z_ref, TORSO_LOW_Z, TORSO_TOP_Z)) / (TORSO_TOP_Z - TORSO_LOW_Z)
    return u, v


def torso_texels(size=LAYER_SIZE):
    """(theta, z_ref) at the centre of every texel of the torso quarter pair, shape (size / 2, size / 2)."""
    columns = (np.arange(size // 2) + 0.5) / (size // 2)
    rows = (np.arange(size // 2) + 0.5) * LAYER_SIZE / size
    span = LAYER_SIZE / 2 - DEAD_ROWS
    z = TORSO_TOP_Z - rows / span * (TORSO_TOP_Z - TORSO_LOW_Z)
    return np.meshgrid((columns - 0.5) * 2 * np.pi, z)
