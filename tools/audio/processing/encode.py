"""Write PCM masters and bit-exact Ogg Vorbis candidates at the factory rate."""

import json
import subprocess
import wave
from pathlib import Path

import numpy as np

from factory.paths import RATE


def write_master(path: Path, audio: np.ndarray) -> None:
    channels = 1 if audio.ndim == 1 else audio.shape[1]
    scaled = np.ascontiguousarray(np.rint(audio * (2**23 - 1)), dtype="<i4")
    pcm24 = scaled.view(np.uint8).reshape(-1, 4)[:, :3].tobytes()
    with wave.open(str(path), "wb") as output:
        output.setparams((channels, 3, RATE, 0, "NONE", "not compressed"))
        output.writeframes(pcm24)


def write_ogg(path: Path, audio: np.ndarray, quality: float = 5.0) -> None:
    channels = 1 if audio.ndim == 1 else audio.shape[1]
    subprocess.run(
        ["ffmpeg", "-nostdin", "-y", "-v", "error", "-f", "f32le", "-ar", str(RATE),
         "-ac", str(channels), "-i", "pipe:0", "-map_metadata", "-1", "-flags:a",
         "+bitexact", "-fflags", "+bitexact", "-c:a", "libvorbis", "-threads", "1", "-q:a", str(quality), str(path)],
        input=np.ascontiguousarray(audio, dtype="<f4").tobytes(),
        check=True,
        timeout=30,
    )


def read_ogg(path: Path, channels: int = 1) -> np.ndarray:
    raw = subprocess.run(
        ["ffmpeg", "-nostdin", "-v", "error", "-i", str(path), "-ac", str(channels), "-ar",
         str(RATE), "-f", "f32le", "pipe:1"],
        check=True,
        capture_output=True,
        timeout=30,
    ).stdout
    samples = np.frombuffer(raw, dtype="<f4")
    return samples if channels == 1 else samples.reshape(-1, channels)


def ogg_format(path: Path) -> tuple[str, int, int]:
    payload = subprocess.check_output(
        ["ffprobe", "-v", "error", "-select_streams", "a:0", "-show_entries",
         "stream=codec_name,sample_rate,channels", "-of", "json", str(path)],
        timeout=15,
    )
    stream = json.loads(payload)["streams"][0]
    return stream["codec_name"], int(stream["sample_rate"]), stream["channels"]
