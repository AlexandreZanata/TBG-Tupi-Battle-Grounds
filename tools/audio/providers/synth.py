"""Physically informed synthesis layers that reinforce recordings: sub weight, air and string body.

These layers support a recorded source. A cue made only of them is a prototype.
"""

import numpy as np
from scipy import signal

from factory.paths import RATE


def _time(seconds: float) -> np.ndarray:
    return np.arange(int(RATE * seconds)) / RATE


def thump(seed: int, start_hz: float = 110.0, end_hz: float = 42.0, sweep_ms: float = 60.0,
          decay_ms: float = 180.0, seconds: float = 0.6) -> np.ndarray:
    """Falling sine body: the chest weight under a shot, a body fall or a heavy step."""
    t = _time(seconds)
    freq = end_hz + (start_hz - end_hz) * np.exp(-t / (sweep_ms / 1000.0))
    phase = 2.0 * np.pi * np.cumsum(freq) / RATE
    env = np.exp(-t / (decay_ms / 1000.0)) * np.minimum(t / 0.002, 1.0)
    return np.sin(phase) * env


def noise_burst(seed: int, low_hz: float = 400.0, high_hz: float = 6000.0, attack_ms: float = 1.0,
                decay_ms: float = 120.0, seconds: float = 0.5) -> np.ndarray:
    """Band-limited noise with a percussive envelope: air blast, powder hiss, grit."""
    rng = np.random.default_rng(seed)
    t = _time(seconds)
    sos = signal.butter(2, [low_hz, min(high_hz, RATE * 0.49)], btype="bandpass", fs=RATE, output="sos")
    noise = signal.sosfilt(sos, rng.standard_normal(len(t)))
    env = np.minimum(t / (attack_ms / 1000.0), 1.0) * np.exp(-t / (decay_ms / 1000.0))
    return noise / (np.abs(noise).max() + 1e-9) * env


def pluck(seed: int, hz: float = 110.0, damping: float = 0.992, brightness: float = 0.5,
          seconds: float = 0.5) -> np.ndarray:
    """Karplus-Strong string: the short vibration of a released bowstring."""
    rng = np.random.default_rng(seed)
    period = max(2, int(RATE / hz))
    line = rng.uniform(-1.0, 1.0, period)
    out = np.empty(int(RATE * seconds))
    previous = 0.0
    for i in range(len(out)):
        value = line[i % period]
        out[i] = value
        line[i % period] = damping * (brightness * value + (1.0 - brightness) * previous)
        previous = value
    return out


def whoosh(seed: int, start_hz: float = 900.0, end_hz: float = 2600.0, q: float = 2.2,
           seconds: float = 0.28, peak_at: float = 0.55) -> np.ndarray:
    """Noise through a moving resonance: a shaft or shot passing the listener."""
    rng = np.random.default_rng(seed)
    n = int(RATE * seconds)
    noise = rng.standard_normal(n)
    out = np.zeros(n)
    block = 96
    state = np.zeros((1, 2))
    for start in range(0, n, block):
        mix = start / max(1, n - block)
        centre = start_hz + (end_hz - start_hz) * (1.0 - abs(2.0 * mix - 1.0) ** 1.5)
        sos = signal.iirpeak(centre, q, fs=RATE)
        sos = signal.tf2sos(*sos)
        out[start : start + block], state = signal.sosfilt(sos, noise[start : start + block], zi=state)
    t = np.arange(n) / n
    env = np.exp(-((t - peak_at) ** 2) / (2.0 * 0.16**2))
    return out / (np.abs(out).max() + 1e-9) * env


def strike(seed: int, hz: float = 880.0, decay_ms: float = 420.0, seconds: float = 0.9,
           detune: float = 0.004) -> np.ndarray:
    """Inharmonic partials of a struck free bar: the ring of a hammer on an anvil."""
    rng = np.random.default_rng(seed)
    t = _time(seconds)
    out = np.zeros(len(t))
    for k, ratio in enumerate((1.0, 2.756, 5.404, 8.933)):
        hz_k = hz * ratio * (1.0 + rng.uniform(-detune, detune))
        if hz_k >= RATE * 0.45:
            continue
        tau = decay_ms / 1000.0 / (1.0 + 0.9 * k)
        phase = rng.uniform(0.0, 2.0 * np.pi)
        out += np.sin(2.0 * np.pi * hz_k * t + phase) * np.exp(-t / tau) / (1.0 + 1.4 * k)
    out *= np.minimum(t / 0.0008, 1.0)
    return out / (np.abs(out).max() + 1e-9)


KINDS = {"thump": thump, "noise_burst": noise_burst, "pluck": pluck, "whoosh": whoosh,
         "strike": strike}


def render(kind: str, seed: int, **params) -> np.ndarray:
    return KINDS[kind](seed, **params)
