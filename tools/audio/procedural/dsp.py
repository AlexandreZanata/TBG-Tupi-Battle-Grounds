"""Reusable, sample-rate-explicit primitives for offline acoustic synthesis."""

import numpy as np
from scipy import signal


def phase(frequency: np.ndarray, rate: int) -> np.ndarray:
    """Integrate frequency in Hz into continuous cycles."""
    return np.cumsum(frequency, dtype=np.float64) / rate


def contour(points: list[float], position: np.ndarray) -> np.ndarray:
    return np.interp(position, np.linspace(0.0, 1.0, len(points)), points)


def band_noise(
    rng: np.random.Generator, count: int, rate: int, low: float, high: float
) -> np.ndarray:
    high = min(high, rate * 0.45)
    sos = signal.butter(2, (low, high), btype="bandpass", fs=rate, output="sos")
    return signal.sosfilt(sos, rng.standard_normal(count))


def drift(rng: np.random.Generator, time: np.ndarray, hz: float) -> np.ndarray:
    """Smooth slow seeded perturbations without per-sample pitch jumps."""
    count = max(3, int(time[-1] * hz) + 2)
    knots = np.arange(count) / hz
    values = rng.uniform(-1.0, 1.0, count)
    return np.interp(time, knots, values)


def smooth_edge(wave: np.ndarray, rate: int, attack_ms: float, release_ms: float) -> np.ndarray:
    """Taper acoustic edges without trimming or changing the cue duration."""
    attack = min(round(rate * attack_ms / 1000), len(wave) // 2)
    release = min(round(rate * release_ms / 1000), len(wave) // 2)
    wave = wave.copy()
    if attack:
        wave[:attack] *= np.sin(np.linspace(0.0, np.pi / 2, attack)) ** 2
    if release:
        wave[-release:] *= np.cos(np.linspace(0.0, np.pi / 2, release)) ** 2
        wave[-1] = 0.0
    return wave


def resonance(wave: np.ndarray, rate: int, hz: float, bandwidth: float) -> np.ndarray:
    """Apply a damped body cavity or narrow formant with stable poles."""
    if not 0 < hz < 0.47 * rate:
        return np.zeros_like(wave)
    numerator, denominator = signal.iirpeak(hz, hz / bandwidth, fs=rate)
    return signal.lfilter(numerator, denominator, wave)


def formant_bank(
    wave: np.ndarray,
    rate: int,
    formants: list[list[float]],
    opening: np.ndarray,
    excursion: float,
) -> np.ndarray:
    """Blend two stable banks to represent articulation around each formant."""
    closed = np.zeros_like(wave)
    opened = np.zeros_like(wave)
    for centre, bandwidth, gain in formants:
        closed += gain * resonance(wave, rate, centre * (1 - excursion), bandwidth)
        opened += gain * resonance(wave, rate, centre * (1 + excursion), bandwidth)
    return closed * (1 - opening) + opened * opening


def unit_rms(wave: np.ndarray) -> np.ndarray:
    """Balance internal layers without dictating the final cue loudness."""
    rms = float(np.sqrt(np.mean(wave**2)))
    return wave / max(rms, 1e-8)
