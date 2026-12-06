"""Anatomical two-bone limb kinematics shared by creature animation generators.

Computes a stable, orthogonal bend plane from the rest pose rather than from the
raw upper-bone vector `knee_rest - hip_rest`. When a limb swings forward or
backward during Walk/Run, the raw upper-bone vector becomes nearly collinear
with the reach direction `ankle - hip`, amplifying tiny lateral rest offsets
into severe outward thigh/elbow kicks or joint inversions.

Key biomechanical properties:
- Rest bend plane is orthogonalized against the rest limb chord
  `ankle_rest - hip_rest`, keeping it nearly perpendicular to the reach axis
  across the entire stride cycle.
- Optional `max_lateral_deg` keeps parasagittal/erect limbs tracking cleanly
  along the direction of travel (and keeps semi-erect ceratopsian forelimbs in
  natural chest-clearing alignment) while leaving `None` untouched for naturally
  sprawled reptiles and amphibians.
- Optional parent orientation strips world-Z yaw (so locomotion pelvis yaw does
  not push knees sideways) while preserving pitch and roll (so `Death` flank
  rolls and rearing attacks transport the limb bend plane smoothly).
"""

from math import atan2, cos, hypot, radians, sin, sqrt, tan


def _sub(a, b):
    return (a[0] - b[0], a[1] - b[1], a[2] - b[2])


def _add(a, b):
    return (a[0] + b[0], a[1] + b[1], a[2] + b[2])


def _scale(v, s):
    return (v[0] * s, v[1] * s, v[2] * s)


def _dot(a, b):
    return a[0] * b[0] + a[1] * b[1] + a[2] * b[2]


def _length(v):
    return sqrt(v[0] * v[0] + v[1] * v[1] + v[2] * v[2])


def _norm(v):
    n = _length(v)
    return (v[0] / n, v[1] / n, v[2] / n) if n > 1e-12 else (0.0, 0.0, 0.0)


def _quat_mul(a, b):
    """Hamilton product for `(w, x, y, z)` quaternions."""
    aw, ax, ay, az = a
    bw, bx, by, bz = b
    return (
        aw * bw - ax * bx - ay * by - az * bz,
        aw * bx + ax * bw + ay * bz - az * by,
        aw * by - ax * bz + ay * bw + az * bx,
        aw * bz + ax * by - ay * bx + az * bw,
    )


def _quat_conj(q):
    return (q[0], -q[1], -q[2], -q[3])


def _quat_rot(q, v):
    """Rotate 3-vector `v` by unit `(w, x, y, z)` quaternion `q`."""
    w, x, y, z = q
    vx, vy, vz = v
    tx = 2.0 * (y * vz - z * vy)
    ty = 2.0 * (z * vx - x * vz)
    tz = 2.0 * (x * vy - y * vx)
    return (
        vx + w * tx + (y * tz - z * ty),
        vy + w * ty + (z * tx - x * tz),
        vz + w * tz + (x * ty - y * tx),
    )


def _as_wxyz(quat):
    """Accept Blender `mathutils.Quaternion` or a `(w, x, y, z)` sequence."""
    if hasattr(quat, "w"):
        return (float(quat.w), float(quat.x), float(quat.y), float(quat.z))
    return (float(quat[0]), float(quat[1]), float(quat[2]), float(quat[3]))


def parent_tilt_quat(parent_pose_quat, parent_rest_quat):
    """Extract parent's pitch + roll relative to rest, stripping world-Z yaw.

    Authoring space is `+Z` up, `-Y` forward, `+X` animal's left. Stripping
    world-Z yaw keeps locomotion knees aligned with the travel plane while
    preserving flank rolls (`Death`) and bipedal rearing pitches (`Windup`/`Attack`).
    """
    pose_q = _as_wxyz(parent_pose_quat)
    rest_q = _as_wxyz(parent_rest_quat)
    delta = _quat_mul(pose_q, _quat_conj(rest_q))
    fwd = _quat_rot(delta, (0.0, -1.0, 0.0))
    horiz = hypot(fwd[0], fwd[1])
    if horiz > 1e-4:
        # Rotating (0, -1, 0) by +yaw about +Z gives (+sin(yaw), -cos(yaw), 0).
        yaw = atan2(fwd[0], -fwd[1])
        half = -0.5 * yaw
        unyaw = (cos(half), 0.0, 0.0, sin(half))
        return _quat_mul(unyaw, delta)
    return delta


def anatomical_bend_pole(
    hip_rest,
    knee_rest,
    ankle_rest,
    *,
    max_lateral_deg=None,
    parent_tilt=None,
):
    """Stable anatomical bend pole orthogonal to the rest limb chord.

    When `max_lateral_deg` is provided, bounds the lateral (`X`) tilt of the
    bend plane relative to the sagittal (`YZ`) plane so parasagittal limbs flex
    cleanly forward/backward instead of kicking outward on deeper flexion.
    """
    chord = _sub(ankle_rest, hip_rest)
    rest_axis = _norm(chord)
    raw = _sub(knee_rest, hip_rest)
    pole = _sub(raw, _scale(rest_axis, _dot(raw, rest_axis)))
    if _length(pole) < 1e-6:
        pole = (0.0, -1.0, 0.0)
    else:
        pole = _norm(pole)

    if max_lateral_deg is not None:
        sag = hypot(pole[1], pole[2])
        if sag > 1e-4:
            limit = sag * tan(radians(max_lateral_deg))
            bx = max(-limit, min(limit, pole[0]))
            pole = _norm((bx, pole[1], pole[2]))

    if parent_tilt is not None:
        pole = _norm(_quat_rot(_as_wxyz(parent_tilt), pole))

    return pole


def solve_two_bone(
    hip,
    target,
    hip_rest,
    knee_rest,
    ankle_rest,
    *,
    max_lateral_deg=None,
    parent_tilt=None,
    pole_override=None,
    eps=1e-4,
):
    """Solve `(knee, ankle)` positions for a two-bone limb with an anatomical bend plane."""
    hip = (float(hip[0]), float(hip[1]), float(hip[2]))
    target = (float(target[0]), float(target[1]), float(target[2]))
    hip_rest = (float(hip_rest[0]), float(hip_rest[1]), float(hip_rest[2]))
    knee_rest = (float(knee_rest[0]), float(knee_rest[1]), float(knee_rest[2]))
    ankle_rest = (float(ankle_rest[0]), float(ankle_rest[1]), float(ankle_rest[2]))

    first = _length(_sub(knee_rest, hip_rest))
    second = _length(_sub(ankle_rest, knee_rest))
    reach = _sub(target, hip)
    raw_len = _length(reach)
    direction = _norm(reach) if raw_len > 1e-9 else (0.0, 0.0, -1.0)
    min_dist = abs(first - second) + eps
    max_dist = first + second - eps
    distance = min(max_dist, max(min_dist, raw_len))

    if pole_override is not None:
        pole = _norm((float(pole_override[0]), float(pole_override[1]), float(pole_override[2])))
    else:
        pole = anatomical_bend_pole(
            hip_rest,
            knee_rest,
            ankle_rest,
            max_lateral_deg=max_lateral_deg,
            parent_tilt=parent_tilt,
        )

    bend = _sub(pole, _scale(direction, _dot(pole, direction)))
    if _length(bend) < 1e-6:
        # Rare extreme pose where reach aligns with pole: fall back to sagittal plane.
        fallback = (0.0, -1.0, 0.0) if abs(direction[1]) < 0.9 else (0.0, 0.0, 1.0)
        bend = _sub(fallback, _scale(direction, _dot(fallback, direction)))
    bend = _norm(bend)

    along = (first * first - second * second + distance * distance) / (2.0 * distance)
    height = sqrt(max(0.0, first * first - along * along))
    knee = _add(_add(hip, _scale(direction, along)), _scale(bend, height))
    ankle = _add(hip, _scale(direction, distance))
    return knee, ankle
