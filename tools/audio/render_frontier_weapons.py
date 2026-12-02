"""Render the frontier arsenal's original mono Foley for the game's positional mixer."""

import hashlib
import json
import math
import random
import struct
import subprocess
from pathlib import Path

AUDIO = Path(__file__).resolve().parents[2] / "assets/audio"
RATE = 48_000

# Each layer has onset, decay, oscillator pitch, pitched gain and filtered noise gain.
CUES = {
    ("pistola-silex-dupla", "shot"): [
        (0, 0.085, 171, 0.31, 0.67),
        (0.068, 0.12, 143, 0.33, 0.71),
    ],
    ("pistola-silex-dupla", "reload"): [
        (0, 0.036, 1280, 0.19, 0.19),
        (0.15, 0.048, 880, 0.17, 0.19),
        (0.32, 0.06, 1720, 0.14, 0.24),
    ],
    ("arco-longo-ipe", "shot"): [
        (0, 0.10, 297, 0.46, 0.10),
        (0.03, 0.19, 870, 0.028, 0.20),
    ],
    ("arco-longo-ipe", "reload"): [
        (0, 0.16, 195, 0.07, 0.16),
        (0.24, 0.18, 263, 0.065, 0.12),
        (0.46, 0.038, 710, 0.12, 0.06),
    ],
    ("mosquete-cacador-alfa", "shot"): [
        (0, 0.046, 530, 0.30, 0.88),
        (0.009, 0.22, 92, 0.83, 0.41),
        (0.075, 0.42, 58, 0.29, 0.23),
    ],
    ("mosquete-cacador-alfa", "reload"): [
        (0, 0.09, 338, 0.15, 0.19),
        (0.27, 0.21, 123, 0.11, 0.21),
        (0.70, 0.18, 164, 0.12, 0.17),
        (1.10, 0.084, 670, 0.22, 0.23),
    ],
}


def render(key, event, layers):
    rng = random.Random(f"{key}/{event}")
    samples = [0.0] * int(
        RATE * (max(start + decay * 2.9 for start, decay, *_ in layers) + 0.025)
    )
    for start, decay, pitch, voiced, rough in layers:
        first = int(RATE * start)
        phase = smooth = 0.0
        for index in range(min(int(2.9 * RATE * decay), len(samples) - first)):
            t = index / RATE
            noise = rng.uniform(-1, 1)
            smooth += (0.24 if pitch > 200 else 0.11) * (noise - smooth)
            phase += math.tau * pitch * (1 - 0.28 * min(t / decay, 1)) / RATE
            envelope = min(t / 0.0018, 1) * math.exp(-2.2 * t / decay)
            air = 0.62 * smooth + 0.38 * noise
            samples[first + index] += envelope * (
                voiced * math.sin(phase) + rough * air
            )
    scale = 0.88 / max(map(abs, samples))
    samples = [x * scale for x in samples]
    pcm = struct.pack(f"<{len(samples)}h", *(round(32767 * s) for s in samples))
    ident = key.replace("-", "_")
    path = f"sfx/weapons/{ident}_{event}.ogg"
    output = AUDIO / path
    subprocess.run(
        [
            "ffmpeg",
            "-y",
            "-v",
            "error",
            "-f",
            "s16le",
            "-ar",
            str(RATE),
            "-ac",
            "1",
            "-i",
            "pipe:0",
            "-c:a",
            "libvorbis",
            "-q:a",
            "5",
            "-fflags",
            "+bitexact",
            str(output),
        ],
        input=pcm,
        check=True,
    )
    data = output.read_bytes()
    return {
        "id": f"sfx_{ident}_{event}",
        "path": path,
        "category": "sfx",
        "entity_key": key,
        "event": event,
        "locale": "",
        "character_id": "",
        "region_key": "",
        "duration_s": round(len(samples) / RATE, 3),
        "sample_rate": RATE,
        "channels": 1,
        "rms_db": round(10 * math.log10(sum(x * x for x in samples) / len(samples)), 1),
        "peak_db": round(20 * math.log10(max(map(abs, samples))), 1),
        "size_bytes": len(data),
        "sha256": hashlib.sha256(data).hexdigest(),
        "generator_mode": "procedural:frontier_foley",
    }


if __name__ == "__main__":
    file = AUDIO / "manifest.json"
    manifest = json.loads(file.read_text())
    cues = [render(*key, layers) for key, layers in CUES.items()]
    ids = {cue["id"] for cue in cues}
    manifest["assets"] = sorted(
        [c for c in manifest["assets"] if c["id"] not in ids] + cues,
        key=lambda c: c["id"],
    )
    file.write_text(json.dumps(manifest, indent=2, ensure_ascii=False) + "\n")
