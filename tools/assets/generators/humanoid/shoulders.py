"""Author clavicle reach, breathing, bipedal gait rhythm and recoil absorption before wrist IK."""

from math import cos, exp, sin, tau


def _clamp(value, lower, upper):
    return min(upper, max(lower, value))


def _pulse(t, onset, width):
    if t <= onset:
        return 0.0
    x = (t - onset) / width
    return x * exp(1.0 - x) * (1.0 - t ** 3)


def sample(clip, phase, side, reach):
    """Return forward protraction and elevation in degrees in the body's mirrored shoulder frame."""
    base = _clamp(reach * 17.0, -2.6, 7.0)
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
    if clip in ("Walk", "Run"):
        # Subtle scapulothoracic gait rhythm: forward-swinging shoulder protracts & slightly lifts;
        # stance-side clavicle subtly settles to counter pelvic obliquity (zero robotic rigid shoulders).
        sign = 1.0 if side == "l" else -1.0
        beat = tau * phase
        is_run = clip == "Run"
        amp_p = 2.6 if is_run else 1.6
        amp_e = 1.9 if is_run else 1.2
        protract = base - sign * amp_p * cos(beat - 0.22)
        elevate = -sign * amp_e * sin(beat - 0.28)
        return _clamp(protract, -5.5, 9.0), elevate
    return base, 0.0
