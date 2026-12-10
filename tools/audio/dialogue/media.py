"""Trim and measure a local ZONOS utterance before encoding a review clip."""

from array import array
import math
import statistics
import subprocess
import sys

SAMPLE_RATE = 16_000
WINDOW = SAMPLE_RATE // 50


def os_tool(argv):
    return subprocess.run(argv, capture_output=True, check=True, timeout=30).stdout


def pcm(path):
    data = os_tool(["ffmpeg", "-nostdin", "-v", "error", "-i", str(path), "-t", "27",
                    "-ac", "1", "-ar", str(SAMPLE_RATE), "-f", "s16le", "-"])
    out = array("h")
    out.frombytes(data)
    if sys.byteorder != "little":
        out.byteswap()
    return out


def audible_span(samples):
    positive = []
    threshold = 170 ** 2
    for offset in range(0, len(samples) - WINDOW + 1, WINDOW):
        if sum(v*v for v in samples[offset:offset+WINDOW]) > threshold * WINDOW:
            positive.append(offset)
    if not positive:
        raise ValueError("utterance is silent")
    longest_gap = max((b-a-WINDOW for a, b in zip(positive, positive[1:])), default=0)
    return positive[0], positive[-1]+WINDOW, longest_gap


def encode(source, destination, text):
    samples = pcm(source)
    start, end, gap = audible_span(samples)
    voiced = (end-start)/SAMPLE_RATE
    if not max(.3, len(text)/42) <= voiced <= min(25, len(text)/5 + 2.5) or gap > SAMPLE_RATE*1.2:
        raise ValueError(f"implausible duration or silence: {voiced:.2f}s with gap {gap/SAMPLE_RATE:.2f}s")
    lead = max(0, start/SAMPLE_RATE - .12)
    tail = min(len(samples)/SAMPLE_RATE, end/SAMPLE_RATE + .20)
    duration = tail-lead
    filters = f"afade=t=in:d=0.010,afade=t=out:st={max(0,duration-.03):.3f}:d=0.03,loudnorm=I=-16:TP=-1.5:LRA=7"
    os_tool(["ffmpeg", "-nostdin", "-v", "error", "-y", "-ss", f"{lead:.4f}",
             "-i", str(source), "-t", f"{duration:.4f}", "-af", filters, "-ac", "1", "-ar", "24000",
             "-c:a", "libvorbis", "-q:a", "3", "-f", "ogg", str(destination)])
    return inspect(destination, text)


def inspect(path, text):
    audio = pcm(path)
    start, end, gap = audible_span(audio)
    peak = max(abs(n) for n in audio)
    if peak >= 32600 or start > SAMPLE_RATE*.23 or len(audio)-end > SAMPLE_RATE*.35 or gap > SAMPLE_RATE*1.25:
        raise ValueError("encoded audio failed the clipping or silence checks")
    return {"duration_s": round(len(audio)/SAMPLE_RATE, 4),
            "peak_dbfs": round(20*math.log10(peak/32768), 2),
            "bytes_per_voiced_second": round(len(text.encode("utf-8"))*SAMPLE_RATE/(end-start), 2)}


def profile_sample(path, text):
    """Track f0 and spectral centroid on voiced windows of the shared calibration line."""
    import numpy as np

    audio = np.asarray(pcm(path), dtype=float) / 32768
    window = 640
    pitch, centroid = [], []
    freqs = np.fft.rfftfreq(window, 1 / SAMPLE_RATE)
    for at in range(0, len(audio)-window, 320):
        x = audio[at:at+window]
        if np.mean(x*x) < .00035:
            continue
        x = (x - np.mean(x))*np.hanning(window)
        spectrum = abs(np.fft.rfft(x))
        centroid.append(float(spectrum@freqs / max(1e-10, sum(spectrum))))
        corr = np.correlate(x, x, mode="full")[window-1:]
        peaks = [i for i in range(37, 251) if corr[i-1] < corr[i] > corr[i+1] and corr[i] > .35*corr[0]]
        if peaks:
            best = max(corr[i] for i in peaks)
            lag = next(i for i in peaks if corr[i] >= .85*best)
            pitch.append(SAMPLE_RATE/lag)
    if not pitch or not centroid:
        raise ValueError(f"{path}: not enough voiced calibration frames")
    return {**inspect(path, text), "f0_hz": round(statistics.median(pitch), 2),
            "centroid_hz": round(statistics.median(centroid), 2)}
