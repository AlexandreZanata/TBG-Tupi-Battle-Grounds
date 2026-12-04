"""Contextual mastering and bounded technical measurements for pilot candidates."""

import numpy as np
from scipy import signal

from factory.paths import RATE
from processing import dsp

MASTER_VERSION = 1
TARGET_LUFS_M = {
    "vocal": -22.0,
    "fauna": -28.0,
    "footsteps": -24.0,
    "weapons": -18.0,
    "weather": -32.0,
    "fire": -31.0,
    "water": -30.0,
    "interface": -27.0,
}
MAX_FRAMES = 30 * RATE
PEAK_LIMIT = -2.0


def checked_array(audio: np.ndarray, channels: int) -> np.ndarray:
    samples = np.asarray(audio, dtype=np.float64)
    shape = (samples.shape[0], channels) if samples.ndim and channels == 2 else samples.shape
    if (channels == 1 and samples.ndim != 1) or (
        channels == 2 and (samples.ndim != 2 or samples.shape != shape)
    ):
        raise ValueError(f"expected {channels} audio channel(s) in frame order")
    if channels not in (1, 2) or not RATE // 20 <= len(samples) <= MAX_FRAMES:
        raise ValueError("candidate duration or channel count is out of bounds")
    if not np.isfinite(samples).all() or not np.any(samples):
        raise ValueError("silence, NaN or infinity in candidate")
    return samples


def true_peak(samples: np.ndarray, loop: bool = False) -> float:
    over = signal.resample_poly(samples, 4, 1, axis=0, padtype="wrap" if loop else "constant")
    return float(np.max(np.abs(over)))


def master(audio: np.ndarray, channels: int, category: str, loop: bool) -> np.ndarray:
    samples = checked_array(audio, channels)
    centered = samples - samples.mean(axis=0)
    sos = signal.butter(4, [23, 16_800], "bandpass", fs=RATE, output="sos")
    if loop:
        warm = RATE // 4
        padding = ((warm, 0),) + ((0, 0),) * (samples.ndim - 1)
        centered = np.pad(centered, padding, mode="wrap")
        filtered = signal.sosfilt(sos, centered, axis=0)[warm:]
    else:
        filtered = signal.sosfilt(sos, centered, axis=0)
        filtered = (dsp.fade(filtered, 1.5, 16.0) if channels == 1 else
                    np.column_stack([dsp.fade(channel, 1.5, 16.0) for channel in filtered.T]))
    measured = dsp.loudness(filtered)
    target = TARGET_LUFS_M[category]
    scaled = dsp.gain(filtered, min(36., target - measured))
    return dsp.gain(scaled, min(0., PEAK_LIMIT - dsp.db(true_peak(scaled, loop))))


def metrics(audio: np.ndarray, loop: bool) -> dict:
    channels = 1 if audio.ndim == 1 else audio.shape[1]
    delta = np.abs(np.diff(audio, axis=0))
    seam = float(np.max(np.abs(audio[-1] - audio[0]))) if loop else None
    power = np.abs(np.fft.rfft(audio, axis=0)) ** 2
    frequencies = np.fft.rfftfreq(len(audio), 1. / RATE)
    by_bin = power if channels == 1 else power.sum(axis=1)
    energy = max(float(by_bin.sum()), dsp.EPS)
    high_power = float(by_bin[frequencies > 20_000.].sum() / energy)
    return {
        "frames": len(audio),
        "channels": channels,
        "rms_dbfs": round(dsp.db(np.sqrt(np.mean(audio**2))), 3),
        "peak_dbfs": round(dsp.db(np.max(np.abs(audio))), 3),
        "true_peak_dbtp_4x": round(dsp.db(true_peak(audio, loop)), 3),
        "lufs_m_max": round(dsp.loudness(audio), 3),
        "max_dc": round(float(np.max(np.abs(audio.mean(axis=0)))), 7),
        "max_step": round(float(np.percentile(delta, 99.9)), 7),
        "loop_jump": round(seam, 7) if seam is not None else None,
        "spectral_centroid_hz": round(float(np.dot(frequencies, by_bin) / energy), 1),
        "ultrasonic_power_fraction": round(high_power, 8),
    }


def enforce(data: dict, where: str, loop: bool) -> None:
    if data["rms_dbfs"] < -58.0 or data["max_dc"] > 0.006:
        raise ValueError(f"{where}: excessive silence or DC offset")
    if data["peak_dbfs"] >= -0.1 or data["true_peak_dbtp_4x"] >= -0.1:
        raise ValueError(f"{where}: clipping or insufficient true-peak headroom")
    if data["ultrasonic_power_fraction"] > 0.005:
        raise ValueError(f"{where}: excessive energy above 20 kHz")
    if loop and data["loop_jump"] > max(0.012, 3.0 * data["max_step"]):
        raise ValueError(f"{where}: discontinuous loop boundary")
