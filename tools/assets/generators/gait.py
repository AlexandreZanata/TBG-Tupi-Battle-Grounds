"""Engine-free gait planning shared by legged generators (SR12).

No-slide rule: during stance a foot moves backward in root space at exactly
the clip's locomotion speed, so a client that plays the clip at
`ground speed / locomotion speed` keeps the foot still on the ground. Swing
uses a cubic Hermite curve whose end velocities match the stance velocity,
so the foot leaves and meets the ground without a slip or a stomp.

Cycle length follows dynamic similarity (Alexander 1976): animals of one
form move alike at equal Froude numbers, so

    stride = C * h * Fr ** 0.3,    Fr = v ** 2 / (g * h)

where `h` is hip height measured on the built skeleton and `v` the
locomotion speed. `C = 2.12` (Alexander's quadruped fit is about 2.3)
reproduces the authored 30-frame Walk of the 1.8 m reference raptor at
1.4 m/s, whose built hip stands 1.104 m high; a larger or smaller animal
from the same generator gets a longer or shorter, slower or quicker cycle,
and its stance travel `v * cycle * duty` stays slide-free by construction.
"""

from math import pi, sin

GRAVITY = 9.81
STRIDE_COEFFICIENT = 2.12


def stride_length(speed, hip_height):
    froude = speed * speed / (GRAVITY * hip_height)
    return STRIDE_COEFFICIENT * hip_height * froude ** 0.3


def cycle_frames(speed, hip_height, fps, minimum=8):
    """Whole frames per loop for `speed` (m/s); a loop always has an integer frame count."""
    return max(minimum, round(fps * stride_length(speed, hip_height) / speed))


def stance_travel(speed, frames, fps, duty):
    """Root-space distance a planted foot travels backward during one stance."""
    return speed * frames / fps * duty


def _hermite(s, start, end, slope):
    s2, s3 = s * s, s * s * s
    return ((2 * s3 - 3 * s2 + 1) * start + (s3 - 2 * s2 + s) * slope
            + (-2 * s3 + 3 * s2) * end + (s3 - s2) * slope)


def foot_track(phase, travel, duty, clearance):
    """Foot position relative to its rest contact for one loop phase in [0, 1).

    Returns (back, up, stance, swing): `back` is the distance behind the rest
    contact (positive = toward the tail), `up` the height above the ground,
    and the stance or swing progress in [0, 1] (the other one is None).
    Contact starts at phase 0.
    """
    if phase < duty:
        progress = phase / duty
        return travel * (progress - 0.5), 0.0, progress, None
    swing = (phase - duty) / (1.0 - duty)
    # Stance speed expressed per unit of swing progress.
    slope = travel / duty * (1.0 - duty)
    back = _hermite(swing, travel / 2, -travel / 2, slope)
    lift = sin(pi * swing)
    return back, clearance * lift ** 1.2, None, swing
