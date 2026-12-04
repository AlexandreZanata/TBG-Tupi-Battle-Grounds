"""Render one existing creature manifest entry offline."""

import json
from pathlib import Path

import numpy as np

from procedural import dsp
from . import creature_foley, creature_voices


ALGORITHM_VERSION = 1
PROFILE_PATH = Path(__file__).with_name("creature_profiles.json")
_catalogue = json.loads(PROFILE_PATH.read_text(encoding="utf-8"))
if _catalogue["version"] != 1:
    raise ValueError("Unsupported game creature audio profile version")
PROFILES = _catalogue["species"]
EVENTS = creature_foley.FOLEY_EVENTS | creature_voices.VOICE_EVENTS


def render(row: dict, seed: int, rate: int) -> np.ndarray:
    """Render exact-duration mono samples from the existing manifest identity."""
    if not row["path"].startswith("sfx/creatures/"):
        raise ValueError(f"Creature generator cannot render {row['path']!r}")
    entity, event = row["entity_key"], row["event"]
    if entity not in PROFILES or event not in EVENTS:
        raise ValueError(f"No procedural creature cue for {entity!r} / {event!r}")
    if row["channels"] != 1:
        raise ValueError(f"Creature cue {row['path']!r} must be mono")
    if not 16_000 <= rate <= 96_000:
        raise ValueError("Creature sample rate must be in the 16000–96000 Hz range")
    count = round(float(row["duration_s"]) * rate)
    if count < 1:
        raise ValueError(f"Creature cue {row['path']!r} has no frames")
    profile = PROFILES[entity]
    if event in creature_foley.FOLEY_EVENTS:
        wave = creature_foley.render(profile, event, count, seed, rate)
        attack = 1.3
    else:
        wave = creature_voices.render(profile, event, count, seed, rate)
        attack = 3.0
    if wave.shape != (count,) or not np.isfinite(wave).all():
        raise ValueError(f"Invalid procedural samples for {row['path']!r}")
    return dsp.smooth_edge(0.84 * np.tanh(wave), rate, attack, min(22.0, count / rate * 210))
