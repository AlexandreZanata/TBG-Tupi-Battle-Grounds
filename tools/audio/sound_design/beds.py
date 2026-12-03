"""Seamless stereo ambience beds: layered field recordings closed into a loop."""

import numpy as np

from factory.paths import RATE
from processing import dsp
from providers import library
from sound_design.render import apply


def _each_channel(frames: np.ndarray, ops: list[dict]) -> np.ndarray:
    return np.stack([apply(frames[:, ch], ops, 0) for ch in range(frames.shape[1])], axis=1)


def _loop(frames: np.ndarray, seconds: float, crossfade_s: float) -> np.ndarray:
    """Fold the excess tail over the head with equal power so the seam cannot be heard."""
    length, overlap = int(RATE * seconds), int(RATE * crossfade_s)
    if len(frames) < length + overlap:
        repeats = -(-(length + overlap) // len(frames))
        frames = np.concatenate([frames] * repeats)
    body = frames[:length].copy()
    tail = frames[length : length + overlap]
    ramp = np.linspace(0.0, np.pi / 2.0, overlap)[:, None]
    body[:overlap] = body[:overlap] * np.sin(ramp) + tail * np.cos(ramp)
    return body


def render(recipe: dict) -> np.ndarray:
    """Mix the layers, close the loop and reach the bed's loudness target."""
    seconds, crossfade = recipe["seconds"], recipe.get("crossfade_s", 3.0)
    mix = np.zeros((int(RATE * seconds), 2))
    for layer in recipe["layers"]:
        frames = library.load(layer["src"], channels=2)
        start, end = layer.get("at", [0.0, len(frames) / RATE])
        frames = _each_channel(frames[int(start * RATE) : int(end * RATE)], layer.get("ops", []))
        mix += dsp.gain(_loop(frames, seconds, crossfade), layer.get("gain_db", 0.0) - dsp.loudness(frames.mean(axis=1), 3000.0))
    target = recipe["target"]
    mix = dsp.gain(mix, target["lufs"] - dsp.loudness(mix.mean(axis=1), 3000.0))
    # Limit the occasional crackle or call instead of lowering the whole bed to fit it.
    return np.stack([dsp.limit(mix[:, ch], target.get("peak_db", -4.0)) for ch in range(2)], axis=1)
