"""Render one cue variant from its recipe: pick takes, process layers, mix and master."""

import hashlib

import numpy as np

from factory.paths import RATE
from processing import dsp
from providers import library, synth

# Recipes may only call these processors.
OPS = {
    "gain", "trim", "align_onset", "fade", "decay", "highpass", "lowpass", "bandpass", "peak", "shelf",
    "varispeed", "rubberband", "saturate", "compress", "limit", "tail", "normalize",
}
SEEDED = {"tail"}


def seed_for(*parts) -> int:
    digest = hashlib.sha256("/".join(str(p) for p in parts).encode()).digest()
    return int.from_bytes(digest[:4], "little")


def apply(x: np.ndarray, ops: list[dict], seed: int) -> np.ndarray:
    for step in ops:
        params = dict(step)
        name = params.pop("op")
        if name not in OPS:
            raise ValueError(f"unknown processor {name!r}")
        if name in SEEDED:
            params.setdefault("seed", seed)
        x = getattr(dsp, name)(x, **params)
    return x


def _source(layer: dict, variant: int, seed: int) -> np.ndarray:
    if "synth" in layer:
        return synth.render(layer["synth"], seed, **layer.get("params", {}))
    whole = library.load(layer["src"])
    takes = layer.get("takes") or [layer.get("at") or [0.0, len(whole) / RATE]]
    start, end = takes[variant % len(takes)]
    return whole[int(start * RATE) : int(end * RATE)].copy()


def _jitter(rng: np.random.Generator, amount: float) -> float:
    return float(rng.uniform(-amount, amount)) if amount else 0.0


def render_variant(recipe_id: str, cue: dict, variant: int, shift_st: float = 0.0) -> np.ndarray:
    """Build one variant. `shift_st` scales a whole species or size profile."""
    rng = np.random.default_rng(seed_for(recipe_id, cue["event"], variant))
    layers = []
    for index, layer in enumerate(cue["layers"]):
        only = layer.get("variants")
        if only is not None and variant not in only:
            continue
        seed = seed_for(recipe_id, cue["event"], variant, index)
        x = _source(layer, variant, seed)
        x = apply(x, layer.get("pre", []), seed)
        speed = layer.get("speed_st", 0.0) + _jitter(rng, layer.get("vary_st", 0.0))
        if "synth" not in layer or layer.get("follow_shift"):
            speed += shift_st
        x = dsp.varispeed(x, speed)
        x = apply(x, layer.get("ops", []), seed)
        x = dsp.fade(x, layer.get("fade_in_ms", 0.5), layer.get("fade_out_ms", 12.0))
        level = layer.get("gain_db", 0.0) + _jitter(rng, layer.get("vary_db", 0.0))
        if layer.get("level", "peak") == "peak":
            x = x / (np.abs(x).max() + 1e-9)
        offset = max(0.0, layer.get("offset_ms", 0.0) + _jitter(rng, layer.get("vary_ms", 0.0)))
        layers.append((x, offset, level))
    mixed = dsp.mix(layers)
    seed = seed_for(recipe_id, cue["event"], variant, "chain")
    mixed = apply(mixed, cue.get("chain", []), seed)
    target = cue.get("target", {})
    mixed = dsp.normalize(mixed, target.get("lufs"), target.get("peak_db", -1.5))
    return dsp.fade(mixed, cue.get("fade_in_ms", 0.3), cue.get("fade_out_ms", 20.0))
