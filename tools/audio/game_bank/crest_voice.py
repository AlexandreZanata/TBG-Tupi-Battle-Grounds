"""Crested hadrosaur voice: larynx and breath driven through a closed-open crest tube."""

import numpy as np
from scipy import signal

from procedural import dsp
from .vocal_gestures import Note, Source, choose, driven, excite, matched

SOURCE = Source(slope=0.9, tremor_hz=6.5, flutter_hz=24.0, spread=0.015, jitter=0.003)


_HOOT = {"breath": 0.28, "rough": 0.04, "attack": 0.24, "decay": 0.55, "lead": 0.10, "nasal": 0.95}


def _hoot(at, span, pitch, level=1.0, **shape) -> Note:
    """A breathy-onset toot sent almost entirely through the crest."""
    return Note("voice", at, span, pitch, level, **{**_HOOT, **shape})


def _grunt(at, span, pitch, level=1.0) -> Note:
    """A rough open-mouth grunt that bypasses most of the crest."""
    return Note("voice", at, span, pitch, level, breath=0.5, rough=0.55, attack=0.08, decay=2.1,
                nasal=0.3)


# Pitch values are multiples of the profile pitch, which sits on the crest tube's lowest
# mode: hoots glide into that mode, hold it, and fall away. Near 3x the larynx holds the
# second (third-harmonic) mode instead. Off-mode glides change the timbre, not the tube.
GESTURES = {
    "call": (
        (_hoot(0.02, 0.94, (0.86, 0.97, 1.00, 1.01, 1.00, 0.99, 0.90)),),
        (_hoot(0.02, 0.47, (0.88, 1.00, 1.00, 0.96)),
         _hoot(0.48, 0.50, (0.92, 1.00, 1.02, 1.00, 0.86), 0.9, lead=0.05)),
    ),
    "alert": (
        (_hoot(0.03, 0.38, (2.80, 3.02, 2.96), attack=0.12, lead=0.05, breath=0.25),
         _hoot(0.50, 0.44, (2.84, 3.05, 2.88), 0.92, attack=0.12, lead=0.04, breath=0.25)),
        (_hoot(0.02, 0.26, (2.86, 3.02), attack=0.14, lead=0.04, breath=0.22),
         _hoot(0.34, 0.26, (2.90, 3.04), 0.9, attack=0.14, lead=0.04, breath=0.22),
         _hoot(0.66, 0.32, (2.92, 3.06, 2.86), 0.95, attack=0.14, lead=0.04, breath=0.24)),
    ),
    "attack": (
        (Note("huff", 0.0, 0.16, level=0.5, attack=0.1, decay=2.5, nasal=0.7),
         _grunt(0.06, 0.34, (0.84, 0.76)), _grunt(0.44, 0.52, (0.88, 0.80, 0.70), 0.92)),
        (_grunt(0.03, 0.46, (0.90, 0.80, 0.72)), _grunt(0.50, 0.46, (0.86, 0.74), 0.85)),
    ),
    "windup": (
        (Note("inhale", 0.0, 0.36, level=0.25, attack=0.5, decay=0.2),
         _hoot(0.30, 0.68, (0.82, 0.92, 0.99, 1.01), attack=0.72, decay=0.1, lead=0.12)),
    ),
    "hit": (
        (_hoot(0.0, 0.95, (2.40, 2.76, 2.50, 1.90), 1.15, breath=0.22, rough=0.38, attack=0.05,
               decay=1.6, lead=0.0, nasal=0.85),),
        (_hoot(0.0, 0.92, (2.55, 2.82, 2.30, 1.70), 1.15, breath=0.24, rough=0.42, attack=0.04,
               decay=1.8, lead=0.0, nasal=0.8),),
    ),
    "death": (
        (_hoot(0.02, 0.80, (1.05, 1.00, 0.86, 0.70, 0.58), breath=0.3, rough=0.25, attack=0.12,
               decay=1.7, lead=0.06, nasal=0.9),
         Note("huff", 0.76, 0.24, level=0.22, attack=0.2, decay=1.6)),
        (_hoot(0.02, 0.42, (1.08, 1.02, 0.92), breath=0.28, rough=0.2, attack=0.12, decay=0.9),
         _hoot(0.40, 0.48, (0.94, 0.80, 0.62, 0.52), 0.7, breath=0.34, rough=0.32, attack=0.1,
               decay=2.0, lead=0.04),
         Note("huff", 0.84, 0.16, level=0.18, attack=0.25, decay=1.4)),
    ),
    "breath": (
        (Note("huff", 0.04, 0.42, level=0.8, attack=0.25, decay=1.1),
         Note("inhale", 0.52, 0.42, level=0.5, attack=0.45, decay=0.4)),
        (Note("inhale", 0.03, 0.40, level=0.5, attack=0.45, decay=0.4),
         Note("huff", 0.48, 0.48, level=0.85, attack=0.2, decay=1.3)),
    ),
    # Rest: soft nasal huffs and a closed-mouth hum through the crest.
    "idle": (
        (Note("huff", 0.05, 0.20, level=0.7, attack=0.18, decay=2.4),
         Note("huff", 0.34, 0.18, level=0.55, attack=0.18, decay=2.4),
         _hoot(0.55, 0.42, (0.95, 0.90), 0.32, breath=0.6, attack=0.3, decay=1.0)),
        (_hoot(0.04, 0.46, (0.92, 0.97, 0.90), 0.3, breath=0.6, attack=0.3, decay=0.9),
         Note("huff", 0.58, 0.22, level=0.65, attack=0.18, decay=2.2)),
    ),
}


def crest_tube(wave: np.ndarray, rate: int, tube_hz: float, loss: float = 0.65,
               damping: float = 0.55) -> np.ndarray:
    """Closed at the larynx, open at the nostril: resonances at odd multiples of tube_hz.

    A round trip inverts once at the open end, so the loop delay (less the low-pass group
    delay) is half a period of the lowest mode. The one-pole low-pass in the loop damps the
    higher modes more than the lowest, as viscous losses at the walls do.
    """
    delay = max(2, round(rate / (2.0 * tube_hz) - damping / (1.0 - damping)))
    feedback = np.zeros(delay + 1)
    feedback[0], feedback[1] = 1.0, -damping
    feedback[delay] += loss * (1.0 - damping)
    return signal.lfilter([1.0, -damping], feedback, wave)


def _mouth(wave: np.ndarray, rate: int, body: float) -> np.ndarray:
    forms = ((2.0, 70.0, 1.0), (4.9, 160.0, 0.6), (10.5, 320.0, 0.3))
    return sum(gain * dsp.resonance(wave, rate, body * ratio, width) for ratio, width, gain in forms)


def render(profile: dict, event: str, count: int, seed: int, rate: int) -> np.ndarray:
    if event not in GESTURES:
        raise ValueError(f"No crest voice gesture for {event!r}")
    rng = np.random.default_rng(seed)
    notes = choose(GESTURES[event], rng)
    # Individuals differ slightly in crest length, and each tunes its larynx to its own crest.
    crest = rng.uniform(0.985, 1.015)
    tuned = {**profile, "pitch_hz": float(profile["pitch_hz"]) * crest}
    air = excite(notes, SOURCE, tuned, count, rng, rate)
    tube = crest_tube(air.nasal, rate, float(profile["tube_hz"]) * crest)
    # Viscous and thermal losses along the narrow passage absorb the highest partials, and
    # a small nostril radiates the time derivative of the flow leaving the tube.
    walls = signal.butter(2, 1200.0 + 2500.0 * float(profile["brightness"]), fs=rate, output="sos")
    nasal = matched(signal.lfilter([1.0, -0.985], [1.0], signal.sosfilt(walls, tube)), air.nasal)
    body = float(profile["body_hz"])
    oral = matched(_mouth(air.oral, rate, body), air.oral)
    chest = matched(dsp.resonance(air.nasal + air.oral, rate, body * 0.55, 30.0), air.nasal + air.oral)
    return driven(nasal + oral + 0.25 * chest, event)
