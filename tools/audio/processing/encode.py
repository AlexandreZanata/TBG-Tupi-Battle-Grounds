"""Write WAV masters and reproducible Ogg Vorbis game files."""

import subprocess
from pathlib import Path

import numpy as np
import soundfile

from factory.paths import RATE


def write_master(path: Path, x: np.ndarray) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    soundfile.write(path, x, RATE, subtype="PCM_24")


def write_ogg(path: Path, x: np.ndarray, quality: float = 5.0) -> bytes:
    """Encode interleaved float samples; mono for positional cues, stereo for beds."""
    channels = 1 if x.ndim == 1 else x.shape[1]
    path.parent.mkdir(parents=True, exist_ok=True)
    subprocess.run(
        ["ffmpeg", "-y", "-v", "error", "-f", "f32le", "-ar", str(RATE), "-ac", str(channels), "-i", "pipe:0",
         "-map_metadata", "-1", "-flags:a", "+bitexact", "-fflags", "+bitexact",
         "-c:a", "libvorbis", "-q:a", str(quality), str(path)],
        input=np.ascontiguousarray(x, dtype="<f4").tobytes(),
        check=True,
    )
    return path.read_bytes()


def read_ogg(path: Path) -> np.ndarray:
    raw = subprocess.run(
        ["ffmpeg", "-v", "error", "-i", str(path), "-ac", "1", "-ar", str(RATE), "-f", "f32le", "-"],
        check=True, capture_output=True,
    ).stdout
    return np.frombuffer(raw, dtype=np.float32).astype(np.float64)
