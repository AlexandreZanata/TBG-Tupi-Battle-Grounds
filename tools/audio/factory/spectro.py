"""Render a waveform and log-frequency spectrogram so a clip can be inspected without speakers."""

import numpy as np
from PIL import Image, ImageDraw
from scipy import signal

from factory.paths import RATE


def render(x: np.ndarray, title: str = "", width: int = 900, height: int = 260) -> Image.Image:
    """Return one labelled panel: waveform on top, 40 Hz to 16 kHz spectrogram below."""
    wave_h = 60
    spec_h = height - wave_h
    nper = 1024
    hop = max(16, min(256, len(x) // width if len(x) > width * 16 else 16))
    if len(x) < nper:
        x = np.pad(x, (0, nper - len(x)))
    freqs, _, sxx = signal.spectrogram(x, fs=RATE, nperseg=nper, noverlap=nper - hop, window="hann")
    level = 10.0 * np.log10(sxx + 1e-12)
    top = level.max()
    level = np.clip((level - (top - 70.0)) / 70.0, 0.0, 1.0)
    bands = np.geomspace(40.0, 16000.0, spec_h)
    rows = np.clip(np.searchsorted(freqs, bands), 0, len(freqs) - 1)
    cols = np.linspace(0, level.shape[1] - 1, width).astype(int)
    grid = level[rows][:, cols][::-1]
    heat = np.stack([grid**0.6 * 255, grid**1.4 * 230, (1.0 - grid) * grid * 4 * 160], axis=-1).astype(np.uint8)
    image = Image.new("RGB", (width, height), (12, 12, 16))
    image.paste(Image.fromarray(heat, "RGB"), (0, wave_h))
    draw = ImageDraw.Draw(image)
    step = max(1, len(x) // width)
    usable = x[: step * width].reshape(-1, step) if len(x) >= step * width else x.reshape(1, -1)
    highs, lows = usable.max(axis=1), usable.min(axis=1)
    scale = (wave_h / 2 - 2) / (np.abs(x).max() + 1e-9)
    for i in range(len(highs)):
        draw.line([(i, wave_h / 2 - highs[i] * scale), (i, wave_h / 2 - lows[i] * scale)], fill=(120, 200, 255))
    for hz in (100, 1000, 10000):
        y = wave_h + spec_h - 1 - int(np.searchsorted(bands, hz))
        draw.line([(0, y), (6, y)], fill=(255, 255, 255))
        draw.text((8, y - 6), f"{hz} Hz", fill=(255, 255, 255))
    seconds = len(x) / RATE
    tick = 0.1 if seconds < 1.5 else 0.5 if seconds < 6 else 2.0 if seconds < 30 else 10.0
    at = 0.0
    while at < seconds:
        px = int(at / seconds * width)
        draw.line([(px, height - 5), (px, height)], fill=(255, 255, 255))
        at += tick
    draw.text((4, 2), f"{title}  {seconds:.2f}s  tick {tick}s", fill=(255, 230, 120))
    return image


def sheet(panels: list[Image.Image], columns: int = 1) -> Image.Image:
    """Stack panels into one contact sheet."""
    width, height = panels[0].size
    rows = -(-len(panels) // columns)
    out = Image.new("RGB", (width * columns, height * rows), (0, 0, 0))
    for i, panel in enumerate(panels):
        out.paste(panel, ((i % columns) * width, (i // columns) * height))
    return out
