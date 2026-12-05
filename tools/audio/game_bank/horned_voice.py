"""Ceratopsian voice: nasal snorts, rumbling grunts and short bellows from a large skull."""

import numpy as np

from procedural import dsp
from .vocal_gestures import Note, Source, choose, driven, excite, matched

SOURCE = Source(slope=1.0, tremor_hz=11.0, flutter_hz=31.0)


def _snort(at, span=0.16, level=1.0) -> Note:
    """A sharp rattling burst of air through the nostrils."""
    return Note("snort", at, span, level=level, attack=0.04, decay=3.8, nasal=1.0)


def _rumble(at, span, pitch=(0.85, 0.80), level=0.5, attack=0.3) -> Note:
    """A low, pulsing, mostly closed-mouth grunt."""
    return Note("voice", at, span, pitch, level, breath=0.18, rough=0.72, attack=attack, decay=0.6,
                nasal=0.7)


_BELLOW = {"breath": 0.2, "rough": 0.35, "attack": 0.12, "decay": 1.1, "nasal": 0.25}


def _bellow(at, span, pitch, level=1.0, **shape) -> Note:
    """A short open-beak call above the rumble register."""
    return Note("voice", at, span, pitch, level, **{**_BELLOW, **shape})


# Pitch values are multiples of the profile pitch: rumbles sit below it, bellows near 1.6x.
GESTURES = {
    "call": (
        (_rumble(0.0, 0.40, level=0.55),
         _bellow(0.33, 0.40, (1.45, 1.70, 1.60, 1.35)),
         _bellow(0.72, 0.27, (1.50, 1.55, 1.30), 0.8)),
        (_snort(0.0, 0.12, 0.8),
         _bellow(0.14, 0.52, (1.40, 1.72, 1.66, 1.38)),
         _rumble(0.62, 0.36, (0.90, 0.82, 0.76), 0.5, 0.2)),
    ),
    "alert": (
        (_snort(0.0, 0.22), _snort(0.25, 0.20, 0.85),
         _bellow(0.50, 0.46, (1.60, 1.85, 1.60), 0.95, rough=0.3, nasal=0.3)),
        (_snort(0.0, 0.26, 1.0),
         _bellow(0.30, 0.66, (1.55, 1.90, 1.75, 1.50), 0.95, rough=0.3)),
    ),
    # Horn thrust: forceful exhale through the nose, then a hard grunt.
    "attack": (
        (Note("snort", 0.0, 0.28, level=1.1, attack=0.03, decay=2.8, nasal=0.8),
         _bellow(0.22, 0.56, (1.15, 1.00, 0.85), 1.05, breath=0.35, rough=0.6, attack=0.06, decay=2.2,
                 nasal=0.35)),
        (Note("huff", 0.0, 0.24, level=1.0, attack=0.03, decay=2.6, nasal=0.75),
         _bellow(0.18, 0.62, (1.25, 1.05, 0.88, 0.80), 1.05, breath=0.32, rough=0.65, attack=0.05,
                 decay=2.0, nasal=0.35)),
    ),
    # Head lowered before a charge: building snorts over a rumble.
    "windup": (
        (_rumble(0.0, 0.95, (0.80, 0.85, 0.92), 0.5, 0.4),
         _snort(0.15, 0.16, 0.6), _snort(0.45, 0.16, 0.8), _snort(0.72, 0.18, 1.0)),
    ),
    "hit": (
        (_bellow(0.0, 0.92, (1.90, 2.30, 2.00, 1.50), 1.15, breath=0.35, rough=0.55, attack=0.04,
                 decay=2.0),),
        (Note("huff", 0.0, 0.18, level=0.6, attack=0.03, decay=3.0, nasal=0.9),
         _bellow(0.06, 0.90, (2.05, 2.40, 1.95, 1.40), 1.15, breath=0.38, rough=0.6, attack=0.04,
                 decay=2.2)),
    ),
    # Collapse: a falling groan whose cycles break up, then a long rattling exhale.
    "death": (
        (_bellow(0.0, 0.78, (1.50, 1.35, 1.05, 0.75, 0.55), breath=0.4, rough=0.5, attack=0.1,
                 decay=1.6, nasal=0.4),
         Note("snort", 0.72, 0.28, level=0.45, attack=0.2, decay=1.2, nasal=1.0)),
        (_bellow(0.0, 0.36, (1.60, 1.70, 1.40), breath=0.35, rough=0.45, attack=0.08, decay=1.0),
         _bellow(0.32, 0.50, (1.20, 0.95, 0.70, 0.52), 0.75, breath=0.45, rough=0.6, attack=0.1,
                 decay=1.8, nasal=0.45),
         Note("huff", 0.80, 0.20, level=0.4, attack=0.2, decay=1.3)),
    ),
    "breath": (
        (Note("huff", 0.02, 0.45, level=0.9, attack=0.12, decay=1.6),
         Note("inhale", 0.52, 0.42, level=0.5, attack=0.45, decay=0.5)),
        (Note("inhale", 0.02, 0.40, level=0.5, attack=0.45, decay=0.5),
         Note("snort", 0.46, 0.40, level=0.7, attack=0.1, decay=2.0)),
    ),
    # Rest: a snort or huff and a soft low rumble.
    "idle": (
        (_snort(0.05, 0.16, 0.9), _rumble(0.30, 0.62, level=0.35, attack=0.35)),
        (Note("huff", 0.04, 0.28, level=0.8, attack=0.12, decay=1.8),
         _rumble(0.36, 0.58, (0.82, 0.86, 0.78), 0.32, 0.4)),
    ),
}


def _cavity(wave: np.ndarray, rate: int, body: float, forms: tuple) -> np.ndarray:
    return sum(gain * dsp.resonance(wave, rate, body * ratio, width) for ratio, width, gain in forms)


# The broad nasal cavity resonates lower than the open beak.
_NOSE = ((2.1, 70.0, 1.0), (5.3, 160.0, 0.6), (11.5, 320.0, 0.4))
_MOUTH = ((3.5, 90.0, 1.0), (8.6, 200.0, 0.75), (17.5, 380.0, 0.5))


def render(profile: dict, event: str, count: int, seed: int, rate: int) -> np.ndarray:
    if event not in GESTURES:
        raise ValueError(f"No ceratopsian voice gesture for {event!r}")
    rng = np.random.default_rng(seed)
    notes = choose(GESTURES[event], rng)
    air = excite(notes, SOURCE, profile, count, rng, rate)
    body = float(profile["body_hz"])
    nasal = matched(_cavity(air.nasal, rate, body, _NOSE), air.nasal)
    oral = matched(_cavity(air.oral, rate, body, _MOUTH), air.oral)
    chest = matched(dsp.resonance(air.nasal + air.oral, rate, body * 0.9, 35.0), air.nasal + air.oral)
    return driven(nasal + oral + 0.45 * chest, event)
