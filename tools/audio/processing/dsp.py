"""Offline signal processing for mono float masters at the factory rate."""

import subprocess

import numpy as np
from scipy import signal

from factory.paths import RATE

EPS = 1e-12


def db(value: float) -> float:
    return 20.0 * np.log10(max(float(value), EPS))


def gain(x: np.ndarray, amount_db: float) -> np.ndarray:
    return x * 10.0 ** (amount_db / 20.0)


def envelope(x: np.ndarray, window_ms: float = 5.0) -> np.ndarray:
    """Peak-hold envelope used for trimming and event detection."""
    size = max(1, int(RATE * window_ms / 1000))
    from scipy.ndimage import maximum_filter1d

    return maximum_filter1d(np.abs(x), size=size, mode="constant")


def trim(x: np.ndarray, threshold_db: float = -48.0, pre_ms: float = 2.0, post_ms: float = 30.0) -> np.ndarray:
    """Remove silence around the event, relative to its own peak."""
    env = envelope(x)
    level = env.max() * 10.0 ** (threshold_db / 20.0)
    active = np.flatnonzero(env > level)
    if active.size == 0:
        return x
    start = max(0, active[0] - int(RATE * pre_ms / 1000))
    end = min(len(x), active[-1] + int(RATE * post_ms / 1000))
    return x[start:end]


def align_onset(x: np.ndarray, threshold_db: float = -24.0, pre_ms: float = 1.5) -> np.ndarray:
    """Start the clip just before its first strong transient so the cue lands on time."""
    env = envelope(x, 1.0)
    level = env.max() * 10.0 ** (threshold_db / 20.0)
    first = int(np.argmax(env > level))
    return x[max(0, first - int(RATE * pre_ms / 1000)) :]


def fade(x: np.ndarray, in_ms: float = 1.0, out_ms: float = 25.0) -> np.ndarray:
    y = x.copy()
    n_in = min(len(y), int(RATE * in_ms / 1000))
    n_out = min(len(y), int(RATE * out_ms / 1000))
    if n_in > 1:
        y[:n_in] *= 0.5 - 0.5 * np.cos(np.pi * np.arange(n_in) / n_in)
    if n_out > 1:
        y[-n_out:] *= 0.5 + 0.5 * np.cos(np.pi * np.arange(n_out) / n_out)
    return y


def decay(x: np.ndarray, start_ms: float, t60_ms: float) -> np.ndarray:
    """Shorten a tail with an exponential fall that begins after the body of the sound."""
    y = x.copy()
    start = int(RATE * start_ms / 1000)
    if start >= len(y):
        return y
    t = np.arange(len(y) - start) / RATE
    y[start:] *= 10.0 ** (-3.0 * t / (t60_ms / 1000.0))
    return y


def _butter(x: np.ndarray, kind: str, hz, order: int) -> np.ndarray:
    # Causal filtering: a zero-phase pass would smear energy ahead of every transient.
    sos = signal.butter(order, hz, btype=kind, fs=RATE, output="sos")
    return signal.sosfilt(sos, x)


def highpass(x: np.ndarray, hz: float, order: int = 2) -> np.ndarray:
    return _butter(x, "highpass", hz, order)


def lowpass(x: np.ndarray, hz: float, order: int = 2) -> np.ndarray:
    return _butter(x, "lowpass", min(hz, RATE * 0.49), order)


def bandpass(x: np.ndarray, low_hz: float, high_hz: float, order: int = 2) -> np.ndarray:
    return _butter(x, "bandpass", [low_hz, min(high_hz, RATE * 0.49)], order)


def _biquad(x: np.ndarray, b, a) -> np.ndarray:
    return signal.lfilter(np.asarray(b) / a[0], np.asarray(a) / a[0], x)


def peak(x: np.ndarray, hz: float, gain_db: float, q: float = 1.0) -> np.ndarray:
    """RBJ peaking equalizer."""
    amp = 10.0 ** (gain_db / 40.0)
    w = 2.0 * np.pi * hz / RATE
    alpha = np.sin(w) / (2.0 * q)
    b = [1 + alpha * amp, -2 * np.cos(w), 1 - alpha * amp]
    a = [1 + alpha / amp, -2 * np.cos(w), 1 - alpha / amp]
    return _biquad(x, b, a)


def shelf(x: np.ndarray, hz: float, gain_db: float, high: bool = False) -> np.ndarray:
    """RBJ low or high shelf with a gentle slope."""
    amp = 10.0 ** (gain_db / 40.0)
    w = 2.0 * np.pi * hz / RATE
    cos, alpha = np.cos(w), np.sin(w) / 2.0 * np.sqrt(2.0)
    root = 2.0 * np.sqrt(amp) * alpha
    sign = -1.0 if high else 1.0
    b = [
        amp * ((amp + 1) - sign * (amp - 1) * cos + root),
        sign * 2 * amp * ((amp - 1) - sign * (amp + 1) * cos),
        amp * ((amp + 1) - sign * (amp - 1) * cos - root),
    ]
    a = [
        (amp + 1) + sign * (amp - 1) * cos + root,
        -sign * 2 * ((amp - 1) + sign * (amp + 1) * cos),
        (amp + 1) + sign * (amp - 1) * cos - root,
    ]
    return _biquad(x, b, a)


def varispeed(x: np.ndarray, semitones: float) -> np.ndarray:
    """Tape-speed pitch change: pitch and duration move together, as in creature design."""
    if abs(semitones) < 1e-6:
        return x
    ratio = 2.0 ** (semitones / 12.0)
    up, down = 1000, max(1, int(round(1000 * ratio)))
    return signal.resample_poly(x, up, down)


def rubberband(x: np.ndarray, pitch_st: float = 0.0, tempo: float = 1.0, formant: bool = True) -> np.ndarray:
    """Independent pitch and duration through ffmpeg's Rubber Band filter."""
    if abs(pitch_st) < 1e-6 and abs(tempo - 1.0) < 1e-6:
        return x
    spec = f"rubberband=pitch={2.0 ** (pitch_st / 12.0):.6f}:tempo={tempo:.6f}"
    spec += ":formant=preserved" if formant else ":formant=shifted"
    spec += ":transients=crisp:pitchq=quality"
    out = subprocess.run(
        ["ffmpeg", "-v", "error", "-f", "f64le", "-ar", str(RATE), "-ac", "1", "-i", "pipe:0",
         "-af", spec, "-f", "f64le", "-ar", str(RATE), "-ac", "1", "pipe:1"],
        input=x.astype("<f8").tobytes(),
        check=True,
        capture_output=True,
    ).stdout
    return np.frombuffer(out, dtype="<f8").copy()


def saturate(x: np.ndarray, drive_db: float) -> np.ndarray:
    """Soft clipping that adds body to transients while keeping the original level."""
    if drive_db <= 0:
        return x
    k = 10.0 ** (drive_db / 20.0)
    ref = np.abs(x).max() + EPS
    return np.tanh(x / ref * k) / np.tanh(k) * ref


def compress(x: np.ndarray, threshold_db: float = -18.0, ratio: float = 3.0, attack_ms: float = 5.0,
             release_ms: float = 80.0, makeup_db: float = 0.0) -> np.ndarray:
    """Feed-forward compressor with a smoothed gain computer."""
    level = 20.0 * np.log10(np.abs(x) + EPS)
    over = np.maximum(level - threshold_db, 0.0)
    target = -over * (1.0 - 1.0 / ratio)
    attack = np.exp(-1.0 / (RATE * attack_ms / 1000))
    release = np.exp(-1.0 / (RATE * release_ms / 1000))
    out = np.empty_like(target)
    state = 0.0
    for i, goal in enumerate(target):
        coef = attack if goal < state else release
        state = coef * state + (1.0 - coef) * goal
        out[i] = state
    return x * 10.0 ** ((out + makeup_db) / 20.0)


def limit(x: np.ndarray, ceiling_db: float = -1.0, lookahead_ms: float = 2.0, release_ms: float = 60.0) -> np.ndarray:
    """Look-ahead peak limiter. Gain is reduced before the peak and recovers smoothly."""
    ceiling = 10.0 ** (ceiling_db / 20.0)
    ahead = max(1, int(RATE * lookahead_ms / 1000))
    from scipy.ndimage import maximum_filter1d, minimum_filter1d

    peaks = maximum_filter1d(np.abs(x), size=2 * ahead + 1, mode="constant")
    needed = np.minimum(1.0, ceiling / (peaks + EPS))
    release = np.exp(-1.0 / (RATE * release_ms / 1000))
    smooth = np.empty_like(needed)
    state = 1.0
    for i, goal in enumerate(needed):
        state = goal if goal < state else release * state + (1.0 - release) * goal
        smooth[i] = state
    smooth = minimum_filter1d(smooth, size=ahead, mode="nearest")
    return np.clip(x * smooth, -ceiling, ceiling)


def tail(x: np.ndarray, seed: int, level_db: float = -24.0, t60_ms: float = 450.0, predelay_ms: float = 18.0,
         low_hz: float = 180.0, high_hz: float = 3200.0) -> np.ndarray:
    """Add an outdoor slap and decay by convolving with a shaped noise response.

    The response is short and band limited: an open field, not a hall.
    """
    rng = np.random.default_rng(seed)
    n = int(RATE * t60_ms / 1000 * 1.3)
    t = np.arange(n) / RATE
    noise = rng.standard_normal(n) * 10.0 ** (-3.0 * t / (t60_ms / 1000.0))
    noise = bandpass(noise, low_hz, high_hz)
    noise /= np.sqrt(np.sum(noise**2)) + EPS
    wet = signal.fftconvolve(x, noise)
    pad = int(RATE * predelay_ms / 1000)
    out = np.zeros(len(wet) + pad)
    out[: len(x)] += x
    out[pad:] += gain(wet, level_db)
    return out


K_SHELF = signal.tf2sos([1.53512485958697, -2.69169618940638, 1.19839281085285],
                        [1.0, -1.69065929318241, 0.73248077421585])
K_HIGH = signal.tf2sos([1.0, -2.0, 1.0], [1.0, -1.99004745483398, 0.99007225036621])


def loudness(x: np.ndarray, window_ms: float = 400.0) -> float:
    """Maximum momentary K-weighted loudness (BS.1770 filters), suited to short events."""
    weighted = signal.sosfilt(K_HIGH, signal.sosfilt(K_SHELF, x, axis=0), axis=0)
    size = min(len(weighted), int(RATE * window_ms / 1000))
    if size == 0:
        return -120.0
    # Running mean by cumulative sum: linear time even for minute-long beds.
    squared = weighted**2
    power_per_frame = squared if x.ndim == 1 else squared.sum(axis=1)
    total = np.cumsum(np.concatenate(([0.0], power_per_frame)))
    power = (total[size:] - total[:-size]) / size
    return -0.691 + 10.0 * np.log10(max(float(power.max()), EPS))


def normalize(x: np.ndarray, lufs: float | None = None, peak_db: float = -1.0) -> np.ndarray:
    """Reach a contextual loudness target, never exceeding the peak ceiling."""
    y = x
    if lufs is not None:
        y = gain(y, lufs - loudness(y))
    top = np.abs(y).max()
    ceiling = 10.0 ** (peak_db / 20.0)
    if lufs is None:
        return y * (ceiling / (top + EPS))
    return limit(y, peak_db) if top > ceiling else y


def events(x: np.ndarray, threshold_db: float = -30.0, min_gap_ms: float = 120.0, min_len_ms: float = 30.0,
           pre_ms: float = 4.0, post_ms: float = 60.0) -> list[tuple[int, int]]:
    """Split a multi-take recording into separate events by its peak envelope."""
    env = envelope(x, 8.0)
    level = env.max() * 10.0 ** (threshold_db / 20.0)
    active = env > level
    edges = np.flatnonzero(np.diff(active.astype(np.int8)))
    bounds = list(edges + 1)
    if active[0]:
        bounds.insert(0, 0)
    if active[-1]:
        bounds.append(len(x))
    spans = [(bounds[i], bounds[i + 1]) for i in range(0, len(bounds) - 1, 2)]
    merged: list[list[int]] = []
    gap = int(RATE * min_gap_ms / 1000)
    for start, end in spans:
        if merged and start - merged[-1][1] < gap:
            merged[-1][1] = end
        else:
            merged.append([start, end])
    pre, post = int(RATE * pre_ms / 1000), int(RATE * post_ms / 1000)
    shortest = int(RATE * min_len_ms / 1000)
    return [(max(0, s - pre), min(len(x), e + post)) for s, e in merged if e - s >= shortest]


def mix(layers: list[tuple[np.ndarray, float, float]]) -> np.ndarray:
    """Sum (signal, offset_ms, gain_db) layers on one timeline."""
    length = max(int(RATE * offset / 1000) + len(sig) for sig, offset, _ in layers)
    out = np.zeros(length)
    for sig, offset, level in layers:
        at = int(RATE * offset / 1000)
        out[at : at + len(sig)] += gain(sig, level)
    return out


def stats(x: np.ndarray) -> dict:
    """Objective measurements recorded in the manifest and the preview sheet."""
    from scipy import fft

    size = fft.next_fast_len(len(x), real=True)
    spectrum = np.abs(fft.rfft(x * np.hanning(len(x)), n=size)) ** 2
    freqs = fft.rfftfreq(size, 1.0 / RATE)
    total = spectrum.sum() + EPS
    centroid = float((spectrum * freqs).sum() / total)
    low = float(spectrum[freqs < 200].sum() / total)
    top = float(np.abs(x).max())
    rms = float(np.sqrt(np.mean(x**2)))
    env = envelope(x, 1.0)
    onset = int(np.argmax(env > env.max() * 0.25)) / RATE
    return {
        "duration_s": round(len(x) / RATE, 3),
        "peak_db": round(db(top), 1),
        "rms_db": round(db(rms), 1),
        "lufs_m": round(loudness(x), 1),
        "crest_db": round(db(top) - db(rms), 1),
        "centroid_hz": round(centroid),
        "low_ratio": round(low, 3),
        "onset_ms": round(onset * 1000, 1),
        "clipped": int(np.sum(np.abs(x) >= 0.999)),
    }


def median_f0(x: np.ndarray, rate: int, low_hz: float = 60.0, high_hz: float = 420.0) -> float:
    """Median fundamental of the voiced frames, by normalized autocorrelation. Zero when unvoiced."""
    frame, hop = int(rate * 0.04), int(rate * 0.01)
    lag_min, lag_max = int(rate / high_hz), int(rate / low_hz)
    if len(x) < frame + lag_max:
        return 0.0
    loud = np.sqrt(np.mean(x**2)) * 0.5
    found = []
    for start in range(0, len(x) - frame - lag_max, hop):
        block = x[start : start + frame + lag_max]
        head = block[:frame] - block[:frame].mean()
        if np.sqrt(np.mean(head**2)) < loud:
            continue
        energy = np.sum(head**2) + EPS
        scores = [np.sum(head * (block[lag : lag + frame] - block[lag : lag + frame].mean())) / energy
                  for lag in range(lag_min, lag_max)]
        best = int(np.argmax(scores))
        if scores[best] > 0.55:
            found.append(rate / (best + lag_min))
    return float(np.median(found)) if len(found) >= 3 else 0.0
