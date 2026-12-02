"""Author the roost's original calls from a voiced whistle and breath noise."""

import hashlib
import json
import math
from pathlib import Path
import random
import struct
import subprocess

ROOT = Path(__file__).resolve().parents[2] / "assets/audio"
RATE = 48_000
# Each syllable lists its onset, length, and starting and ending fundamental in Hz.
PHRASES = {
    "call": [(0.04, .23, 385, 590), (.33, .19, 520, 410), (.61, .38, 465, 225)],
    "attack": [(0.01, .09, 620, 740), (.10, .28, 700, 235)],
    "death": [(0.02, .22, 510, 285), (.25, .54, 320, 92)],
}


def synthesize(phrase, alpha):
    duration = phrase[-1][0] + phrase[-1][1] + .08
    samples = [0.0] * math.ceil(duration * RATE)
    rng = random.Random(712 if alpha else 181)
    last_noise = phase = 0.0
    for onset, length, high, low in phrase:
        for i in range(int(length * RATE)):
            t = i / RATE
            u = t / length
            pitch = (high + (low - high) * u) * (.72 if alpha else 1.0)
            pitch *= 1 + .027 * math.sin(math.tau * 28 * t)
            phase += math.tau * pitch / RATE
            envelope = min(t / .019, 1) * math.sin(math.pi * u) ** .7
            breath = rng.uniform(-1, 1)
            last_noise += .18 * (breath - last_noise)
            voice = math.sin(phase) + .47 * math.sin(2 * phase) + .16 * math.sin(4 * phase)
            rattle = 1 - .28 * math.sin(math.tau * (36 if alpha else 47) * t) ** 2
            samples[int(onset * RATE) + i] += envelope * (.45 * voice * rattle + .52 * last_noise)
    return samples


def render(key, event, phrase):
    samples = synthesize(phrase, key.endswith("alpha"))
    pcm = struct.pack(f"<{len(samples)}h", *(round(32767 * x) for x in samples))
    name = key.replace("-", "_")
    relative = f"sfx/creatures/{name}_{event}.ogg"
    output = ROOT / relative
    subprocess.run(["ffmpeg", "-y", "-v", "error", "-f", "s16le", "-ac", "1",
                    "-ar", str(RATE), "-i", "pipe:0", "-c:a", "libvorbis", "-q:a", "5",
                    "-fflags", "+bitexact", str(output)], input=pcm, check=True)
    data = output.read_bytes()
    return dict(id=f"sfx_{name}_{event}", path=relative, category="sfx",
                entity_key=key, event=event, locale="", character_id="", region_key="",
                duration_s=round(len(samples)/RATE, 3), sample_rate=RATE, channels=1,
                rms_db=round(10*math.log10(sum(x*x for x in samples)/len(samples)), 1),
                peak_db=round(20*math.log10(max(map(abs, samples))), 1), size_bytes=len(data),
                sha256=hashlib.sha256(data).hexdigest(), generator_mode="procedural:voiced_bird")


if __name__ == "__main__":
    manifest = ROOT / "manifest.json"
    doc = json.loads(manifest.read_text())
    entries = {e["id"]: e for e in doc["assets"]}
    for species in ("terror-bird", "terror-bird-alpha"):
        for action, phrase in PHRASES.items():
            cue = render(species, action, phrase)
            entries[cue["id"]] = cue
    doc["assets"] = sorted(entries.values(), key=lambda entry: entry["id"])
    manifest.write_text(json.dumps(doc, indent=2, ensure_ascii=False) + "\n")
