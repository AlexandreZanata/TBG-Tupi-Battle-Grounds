"""Five anatomical digits per side using the existing hand, thumb and grouped finger joints."""

from mathutils import Vector
from ..skeleton import ARM


def build(p, side, s):
    names = {k: f"{k}_{side}" for k in ("forearm", "hand", "thumb", "fingers")}
    wrist = Vector(ARM["wrist"])
    wrist.x *= s
    along = Vector((s * 0.707, 0, -0.707))
    dorsal = Vector((s * 0.707, 0, 0.707))
    wide = Vector((0, 1, 0))

    def at(u, v, w):
        return wrist + along * u + wide * v + dorsal * w

    hand = names["hand"]
    fingers = names["fingers"]
    thumb = names["thumb"]
    p.tube(
        [
            (at(-0.014, 0, 0), 0.025, 0.023, [(hand, 0.4), (names["forearm"], 0.6)]),
            (at(0.005, 0, 0), 0.028, 0.019, hand),
            (at(0.033, 0.001, 0), 0.036, 0.019, hand),
            (at(0.060, 0.001, -0.001), 0.039, 0.0165, hand),
            (at(0.076, 0.004, -0.002), 0.036, 0.014, hand),
        ],
        "skin",
        10,
    )
    for idx, (v, length, radius) in enumerate(
        ((-0.023, 0.066, 0.0093), (-0.0048, 0.074, 0.0098), (0.0143, 0.069, 0.0091), (0.032, 0.054, 0.0077))
    ):
        start = 0.069 if idx in (1, 2) else 0.065
        sweep = (idx - 1.45) * 0.002

        def finger(t):
            return at(start + length * t, v + sweep * t, -0.002 - (0.004 + 0.010 * (idx / 3)) * t * t)

        p.tube(
            [
                (finger(0), radius * 1.07, radius * 1.13, [(hand, 0.75), (fingers, 0.25)]),
                (finger(0.48), radius * 0.88, radius * 0.85, fingers),
                (finger(0.72), radius * 0.83, radius * 0.79, fingers),
                (finger(1), radius * 0.36, radius * 0.35, fingers),
            ],
            "skin",
            5,
        )
        # Nail beds are low relief and follow the nail-side tangent across each distal phalanx.
        nail = []
        for t, span in ((0.75, 0.58), (0.83, 0.68), (0.94, 0.52)):
            top = finger(t) + dorsal * radius * (0.76 if t < 0.9 else 0.60)
            nail.append([p.point(top + wide * q * radius * span, fingers) for q in (-1, 1)])
        p.grid(nail, "ear", reverse=s < 0, wrap=False)
    p.tube(
        [
            (at(0.013, -0.018, -0.004), 0.019, 0.015, [(hand, 0.70), (thumb, 0.30)]),
            (at(0.025, -0.035, -0.008), 0.015, 0.014, thumb),
            (at(0.037, -0.051, -0.014), 0.012, 0.011, thumb),
            (at(0.053, -0.059, -0.023), 0.011, 0.009, thumb),
            (at(0.068, -0.058, -0.030), 0.007, 0.007, thumb),
            (at(0.072, -0.056, -0.031), 0.004, 0.004, thumb),
        ],
        "skin",
        7,
    )
