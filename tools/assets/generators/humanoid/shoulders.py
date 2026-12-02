"""Author clavicle reach, breathing and staggered shoulder absorption before wrist IK."""

from math import exp, sin, tau


def _clamp(value, lower, upper):
    return min(upper, max(lower, value))


def _pulse(t, onset, width):
    if t <= onset:
        return 0.0
    x = (t - onset) / width
    return x * exp(1.0 - x) * (1.0 - t ** 3)


def sample(clip, phase, side, reach):
    """Return forward protraction and elevation in degrees in the body's mirrored shoulder frame."""
    base = _clamp(reach * 16.0, -1.9, 6.5)
    if clip in ("Shoot", "RideShoot"):
        # The stock loads the right girdle first; the supporting elbow takes up the impulse later.
        if side == "r":
            impulse = _pulse(phase, 0.0, 0.12)
            return base - 9.5 * impulse, 4.0 * impulse
        impulse = _pulse(phase, 0.07, 0.19)
        return base - 3.2 * impulse, -1.8 * impulse
    if clip in ("Idle", "RideIdle", "Aim", "RideAim"):
        inhale = sin(tau * phase) + 0.18 * sin(2.0 * tau * phase)
        scale = 0.55 if clip.endswith("Aim") else 1.0
        return base - 0.5 * inhale * scale, (1.5 if side == "r" else 1.1) * inhale * scale
    return base, 0.0
