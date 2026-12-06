"""Circular synthesis primitives of the looping gateway hums (ADR-0061).

Every helper treats its buffer as one period of an endless loop: filters run after a warm-up
taken from the buffer's own tail, reverberation is a circular convolution, events wrap across
the end and tones are snapped to whole cycles. The last sample therefore flows into the first
without any crossfade.
"""

import numpy as np
from scipy import signal

from procedural.effect_environment import _cycle, _periodic_noise

WARM_SECONDS = 1.5


def snap(hz: float, size: int, rate: int) -> float:
    """The nearest frequency with a whole number of cycles in the loop."""
    return max(1, round(hz * size / rate)) * rate / size


def tone(time: np.ndarray, rate: int, hz: float, phase: float = 0.0) -> np.ndarray:
    return np.sin(2.0 * np.pi * snap(hz, len(time), rate) * time + phase)


def circular(apply, wave: np.ndarray, rate: int, warm: float = WARM_SECONDS) -> np.ndarray:
    """Run a causal filter as if the loop had always been playing."""
    lead = min(len(wave), int(rate * warm))
    padded = np.concatenate((wave[-lead:], wave), axis=0)
    return apply(padded)[lead:]


def sos(wave: np.ndarray, rate: int, kind: str, hz, order: int = 2) -> np.ndarray:
    section = signal.butter(order, hz, kind, fs=rate, output="sos")
    return circular(lambda x: signal.sosfilt(section, x, axis=0), wave, rate)


def peak(wave: np.ndarray, rate: int, hz: float, q: float) -> np.ndarray:
    b, a = signal.iirpeak(hz, q, fs=rate)
    return circular(lambda x: signal.lfilter(b, a, x, axis=0), wave, rate)


def noise(rng, size: int, rate: int, low: float, high: float) -> np.ndarray:
    """Periodic band noise normalized to unit RMS."""
    wave = _periodic_noise(size, rate, rng, low, high)
    return wave / max(float(np.sqrt(np.mean(wave**2))), 1e-12)


def drift(rng, size: int, knots: int, low: float = 0.0, high: float = 1.0) -> np.ndarray:
    """A periodic, smooth control curve between `low` and `high`."""
    return low + (high - low) * _cycle(size, rng, knots)


def room(wave: np.ndarray, rate: int, rng, seconds: float, damping_hz: float,
         wet: float) -> np.ndarray:
    """A circular diffuse tail: exponentially decaying, low-passed noise convolved by FFT."""
    size = len(wave)
    length = min(size, int(rate * seconds * 1.6))
    t = np.arange(length) / rate
    response = rng.standard_normal(length) * np.exp(-6.9 * t / seconds)
    response = signal.sosfilt(signal.butter(2, damping_hz, "lowpass", fs=rate, output="sos"), response)
    response[: int(0.012 * rate)] *= np.linspace(0.0, 1.0, int(0.012 * rate))
    response /= max(float(np.sqrt(np.sum(response**2))), 1e-12)
    padded = np.zeros(size)
    padded[:length] = response
    spectrum = np.fft.rfft(padded)
    if wave.ndim == 1:
        tail = np.fft.irfft(np.fft.rfft(wave) * spectrum, n=size)
    else:
        tail = np.fft.irfft(np.fft.rfft(wave, axis=0) * spectrum[:, None], n=size, axis=0)
    return (1.0 - wet) * wave + wet * tail


def place(track: np.ndarray, wave: np.ndarray, start: int, pan: float | None = None) -> None:
    """Add `wave` at `start`, wrapping across the loop end; `pan` in [-1, 1] for stereo tracks."""
    index = (start + np.arange(len(wave))) % len(track)
    if track.ndim == 1:
        np.add.at(track, index, wave)
        return
    angle = (0.0 if pan is None else pan) * np.pi / 4 + np.pi / 4
    np.add.at(track, (index, 0), wave * np.cos(angle))
    np.add.at(track, (index, 1), wave * np.sin(angle))


def onsets(rng, size: int, rate: int, mean_gap: float, jitter: float, guard: float = 0.0) -> list[int]:
    """Irregular event starts around the loop with roughly `mean_gap` seconds between them."""
    count = max(1, round(size / rate / mean_gap))
    base = (np.arange(count) + rng.uniform(0.0, 1.0)) * size / count
    spread = rng.uniform(-jitter, jitter, count) * mean_gap * rate
    starts = (base + spread).astype(np.int64) % size
    edge = int(guard * rate)
    return sorted(int(s) for s in starts if edge <= s <= size - edge) if edge else sorted(map(int, starts))


def stereo(left: np.ndarray, right: np.ndarray, width: float) -> np.ndarray:
    """Mid/side blend of two decorrelated beds; `width` below 1 keeps the fold-down solid."""
    mid, side = 0.5 * (left + right), 0.5 * (left - right)
    return np.column_stack((mid + width * side, mid - width * side))


def hann(length: int) -> np.ndarray:
    return np.hanning(max(3, length))


def best_seam(audio: np.ndarray, rate: int, window_ms: float = 20.0, step_ms: float = 5.0) -> int:
    """The loop start whose neighbouring windows match in level, preferring steady, quiet spots.

    A periodic buffer can start anywhere; editors pick the seam away from transients. The
    rotation keeps every sample, so duration, loudness and spectrum are unchanged.
    """
    mono = audio if audio.ndim == 1 else audio.mean(axis=1)
    size, width = len(mono), int(rate * window_ms / 1000)
    power = np.concatenate((mono, mono[:width])) ** 2
    total = np.concatenate(([0.0], np.cumsum(power)))
    level = 10.0 * np.log10(np.maximum((total[width:] - total[:-width])[:size] / width, 1e-20))
    median = float(np.median(level))
    best, score = 0, np.inf
    for start in range(0, size, int(rate * step_ms / 1000)):
        after, before = level[start], level[(start - width) % size]
        local = max(after, before)
        candidate = abs(after - before) + 0.25 * max(0.0, local - median)
        if candidate < score:
            best, score = start, candidate
    return best
