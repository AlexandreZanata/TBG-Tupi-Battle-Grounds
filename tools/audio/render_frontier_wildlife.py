#!/usr/bin/env python3
"""Synthesize the original River Basin and Ancient Highlands wildlife and ambience."""

import hashlib
import json
import math
import random
import struct
import subprocess
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2] / "assets/audio"
RATE = 24000
TAU = math.tau


def animal(name, event):
    wet = name.startswith("irritator")
    alpha = name.endswith("-alpha")
    duration = {"step": 0.23, "attack": 0.57, "death": 1.09, "call": 1.34}[event]
    base = (128 if wet else 62) * (0.77 if alpha else 1)
    rng = random.Random(name + event)
    low = mid = phase = 0.
    sound = []
    for i in range(round(duration * RATE)):
        t = i / RATE
        u = t / duration
        noise = rng.uniform(-1, 1)
        low += 0.035 * (noise - low)
        mid += 0.28 * (noise - mid)
        if event == "step":
            # A wet double slap for the bank runner, a padded heel with falling grit for the sloth.
            tap = math.exp(-t * 30) + 0.38 * math.exp(-abs(t - 0.07) * 65)
            raw = (mid * 0.76 + 0.27 * math.sin(TAU * (base / 2) * t)) if wet else (
                0.5 * math.sin(TAU * (68 * t - 65 * t*t)) + low * 1.35)
            sample = raw * tap * min(1, t / 0.004)
        else:
            contour = {"call": 0.92 + 0.33 * math.sin(TAU * u) - 0.22 * u,
                       "attack": 1.70 - 1.10 * u, "death": 1.24 - 0.83 * u}[event]
            phase += TAU * base * contour / RATE
            breath = mid if wet else low
            formant = math.sin(phase) + 0.37 * math.sin(2 * phase) + 0.17 * math.sin(5 * phase)
            pulse = (0.78 + 0.22 * math.sin(TAU * (19 if wet else 11) * t))
            env = math.sin(math.pi * u) ** 0.70 * min(1., t / 0.019)
            if event == "call" and wet:
                env *= 1 - 0.8 * math.exp(-((u - 0.46) / 0.09)**2)
            sample = env * (0.38 * formant * pulse + 0.60 * breath)
        sound.append(sample)
    return sound


def habitat(wet):
    # Crossfade both ends of the noise bed to keep the ambient loop continuous.
    rng = random.Random(317 if wet else 421)
    low = mid = 0.
    samples = []
    duration = 12
    overlap = RATE
    for i in range(RATE * duration + overlap):
        t = i / RATE
        white = rng.uniform(-1, 1)
        low += 0.009 * (white - low)
        mid += 0.17 * (white - mid)
        gust = 0.7 + 0.15 * math.sin(TAU * t / 6) + 0.11 * math.sin(TAU * t / 4)
        if wet:
            wash = (0.19 * mid + 0.44 * low) * gust
            plip = (t + 0.18 * math.sin(TAU * t / 6)) % 1.5
            wash += 0.047 * math.exp(-plip * 24) * math.sin(TAU * (770 * plip + 800 * plip**2))
        else:
            wash = (0.89 * low + 0.06 * mid) * gust
            chirp = t % 6 - 2.4
            if 0 < chirp < 0.43:
                wash += 0.027 * math.sin(math.pi * chirp / .43)**2 * math.sin(TAU * (1770 * chirp - 410 * chirp**2))
        samples.append(wash)
    for i in range(overlap):
        blend = i / overlap
        samples[i] = blend * samples[i] + (1. - blend) * samples[RATE * duration + i]
    return samples[:RATE * duration]


def save(samples, name, category, **tags):
    relative = f"sfx/creatures/{name}.ogg" if category == "sfx" else f"ambient/{name}.ogg"
    pcm = struct.pack(f"<{len(samples)}h", *(round(32767 * max(-1, min(1, x))) for x in samples))
    target = ROOT / relative
    subprocess.run(["ffmpeg", "-y", "-v", "error", "-f", "s16le", "-ac", "1",
                    "-ar", str(RATE), "-i", "pipe:0", "-c:a", "libvorbis", "-q:a", "4",
                    "-fflags", "+bitexact", str(target)], input=pcm, check=True)
    data = target.read_bytes()
    return dict(id=f"{category}_{name}", path=relative, category=category, locale="",
                character_id="", duration_s=round(len(samples)/RATE, 3), sample_rate=RATE,
                channels=1, rms_db=round(10*math.log10(sum(x*x for x in samples)/len(samples)), 1),
                peak_db=round(20*math.log10(max(map(abs, samples))), 1), size_bytes=len(data),
                sha256=hashlib.sha256(data).hexdigest(), generator_mode="procedural:frontier_wildlife", **tags)


def main():
    manifest = ROOT / "manifest.json"
    doc = json.loads(manifest.read_text())
    entries = {e["id"]: e for e in doc["assets"]}
    for key in ("irritator", "irritator-alpha", "megatherium", "megatherium-alpha"):
        for event in ("attack", "call", "death", "step"):
            cue = save(animal(key, event), key.replace("-", "_") + "_" + event, "sfx",
                       entity_key=key, event=event, region_key="")
            entries[cue["id"]] = cue
    for key in ("river-basin", "ancient-highlands"):
        cue = save(habitat(key == "river-basin"), key.replace("-", "_"), "ambient",
                   entity_key="", event="", region_key=key)
        entries[cue["id"]] = cue
    doc["assets"] = sorted(entries.values(), key=lambda e: e["id"])
    manifest.write_text(json.dumps(doc, indent=2, ensure_ascii=False) + "\n")


if __name__ == "__main__":
    main()
