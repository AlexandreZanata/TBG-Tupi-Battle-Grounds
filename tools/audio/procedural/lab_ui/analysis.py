"""Extract bounded plot data from the verified candidate WAV master."""

from io import BytesIO

import numpy as np
from scipy import signal
from scipy.io import wavfile


WAVE_COLUMNS = 440
SPECTROGRAM_COLUMNS = 176
FREQUENCY_BANDS = 72
FLOOR_DB = -90


def _samples(raw):
    rate, data = wavfile.read(BytesIO(raw))
    if data.ndim == 2:
        index = np.argmax(np.mean(np.square(data, dtype=np.float64), axis=0))
        data = data[:, index]
    if data.ndim != 1 or data.size < 32 or rate < 8000 or rate > 192000:
        raise ValueError("Unsupported sound for analysis")
    if np.issubdtype(data.dtype, np.signedinteger):
        data = data.astype(np.float64) / abs(np.iinfo(data.dtype).min)
    elif np.issubdtype(data.dtype, np.unsignedinteger):
        half = (np.iinfo(data.dtype).max + 1) / 2
        data = (data.astype(np.float64) - half) / half
    if not np.isfinite(data).all():
        raise ValueError("Audio contains non-finite samples")
    return rate, data


def _decibels(power):
    return np.rint(10 * np.log10(np.maximum(power, 1e-9))).clip(FLOOR_DB, 0).astype(int)


def plots(raw):
    rate, data = _samples(raw)
    fmin, fmax = 40, min(16000, int(rate * 0.48))
    bands = np.geomspace(fmin, fmax, FREQUENCY_BANDS)
    size = min(2048, data.size)
    overlap = size * 3 // 4
    freqs, times, power = signal.spectrogram(
        data, fs=rate, nperseg=size, noverlap=overlap, scaling="spectrum",
    )
    spectrum = np.interp(bands, freqs, power.mean(axis=1))
    sampled = np.linspace(0, len(times) - 1, min(SPECTROGRAM_COLUMNS, len(times))).astype(int)
    intensity = np.stack([np.interp(bands, freqs, power[:, column]) for column in sampled])
    waveform = [
        [round(float(part.min()), 4), round(float(part.max()), 4)]
        for part in np.array_split(data, min(WAVE_COLUMNS, len(data)))
    ]
    return {
        "duration": len(data) / rate,
        "frequency_range": [fmin, fmax],
        "floor": FLOOR_DB,
        "waveform": waveform,
        "spectrum": _decibels(spectrum).tolist(),
        "spectrogram": _decibels(intensity.T).tolist(),
    }
