"""Select, master and install character voice lines from scored takes."""

import hashlib
import json

import numpy as np
import soundfile
from scipy import signal

from factory import catalog
from factory.paths import ASSETS, CACHE, MASTERS, RATE, TOOLS
from processing import dsp, encode

SPEC = TOOLS / "voice_design/voices.json"
LOCALE_DIR = {"pt-BR": "pt_br", "en-US": "en_us"}
LOCALE_TAG = {"pt-BR": "pt", "en-US": "en"}
# A dialogue level that sits under gunfire and above ambience.
TARGET_LUFS, PEAK_DB = -19.0, -3.0


def spec() -> dict:
    return json.loads(SPEC.read_text())


def fingerprint() -> str:
    return hashlib.sha256(SPEC.read_bytes()).hexdigest()


def profiles() -> list[str]:
    return [f"voice/{name}" for name in spec()["profiles"]]


def scored(recipe_id: str) -> bool:
    """Voice takes exist and were scored for this profile."""
    return (CACHE / "voices/takes" / recipe_id.split("/", 1)[1] / "scores.json").exists()


def pitch_of(name: str, take: dict) -> float:
    """Median fundamental of one take in hertz."""
    audio, rate = soundfile.read(CACHE / "voices/takes" / name / take["file"], dtype="float64")
    return dsp.median_f0(audio if audio.ndim == 1 else audio.mean(axis=1), rate)


def drift(take: dict, anchor_hz: float) -> float:
    """Distance in semitones between a take's pitch and the profile's reference voice."""
    if take["f0_hz"] <= 0.0 or anchor_hz <= 0.0:
        return 12.0
    return abs(12.0 * np.log2(take["f0_hz"] / anchor_hz))


def choose(takes: list[dict], anchor_hz: float) -> dict:
    """Prefer takes that say the line, then the one whose pitch stays closest to the reference.

    The speaker embedding scores 0.93 to 0.98 even between different characters,
    so it only breaks ties. Emotional lines legitimately move the pitch; the
    reference keeps the identity from wandering between takes.
    """
    expected = 0.35 + 0.075 * len(takes[0]["text"])
    sane = [take for take in takes if take["duration_s"] <= max(1.2, 2.3 * expected)] or takes
    best_text = max(take["text_match"] for take in sane)
    faithful = [take for take in sane if take["text_match"] >= max(0.8, best_text - 0.08)] or \
               [take for take in sane if take["text_match"] == best_text]
    return min(faithful, key=lambda take: (round(drift(take, anchor_hz), 1), -take["speaker_match"]))


def master(path) -> np.ndarray:
    audio, rate = soundfile.read(path, dtype="float64")
    if audio.ndim > 1:
        audio = audio.mean(axis=1)
    audio = signal.resample_poly(audio, RATE, rate)
    audio = dsp.trim(audio, threshold_db=-42.0, pre_ms=8.0, post_ms=60.0)
    audio = dsp.highpass(audio, 70.0)
    audio = dsp.compress(audio, threshold_db=-22.0, ratio=2.2, attack_ms=6.0, release_ms=120.0)
    audio = dsp.normalize(audio, TARGET_LUFS, PEAK_DB)
    return dsp.fade(audio, 4.0, 45.0)


def build(recipe_id: str, manifest: dict, registry: dict) -> list[dict]:
    name = recipe_id.split("/", 1)[1]
    book = spec()
    profile = book["profiles"][name]
    scores = json.loads((CACHE / "voices/takes" / name / "scores.json").read_text())
    lines: dict[tuple, list[dict]] = {}
    anchors: dict[str, float] = {}
    for take in scores:
        take["f0_hz"] = round(pitch_of(name, take), 1)
        if take["event"] == "reference":
            anchors[take["locale"]] = take["f0_hz"]
        else:
            lines.setdefault((take["locale"], take["event"], take["number"]), []).append(take)
    rows, provenance = [], {}
    for (locale, event, number), takes in sorted(lines.items()):
        take = choose(takes, anchors[locale])
        audio = master(CACHE / "voices/takes" / name / take["file"])
        stem = f"{event}_{number:02d}"
        relative = f"voices/{name}/{LOCALE_DIR[locale]}/{stem}.ogg"
        encode.write_master(MASTERS / "voices" / name / LOCALE_DIR[locale] / f"{stem}.wav", audio)
        data = encode.write_ogg(ASSETS / relative, audio, quality=3.0)
        measured = dsp.stats(encode.read_ogg(ASSETS / relative))
        row = {
            "id": f"{profile['prefix']}_{LOCALE_TAG[locale]}_{stem}",
            "path": relative,
            "category": "voice",
            "entity_key": "",
            "event": event,
            "locale": locale,
            "character_id": name,
            "region_key": "",
            "duration_s": measured["duration_s"],
            "sample_rate": RATE,
            "channels": 1,
            "rms_db": measured["rms_db"],
            "peak_db": measured["peak_db"],
            "lufs_m": measured["lufs_m"],
            "size_bytes": len(data),
            "sha256": hashlib.sha256(data).hexdigest(),
            "generator_mode": f"factory:{recipe_id}@v{book['version']}",
        }
        rows.append(row)
        provenance[row["id"]] = {
            "recipe": "voice_design/voices.json",
            "recipe_version": book["version"],
            "recipe_sha256": fingerprint(),
            "origin": "original synthetic voice; no real speaker was cloned",
            "sources": [],
            "model": book["model"]["design"],
            "model_license": book["model"]["license"],
            "prompt": take["instruct"],
            "text": take["text"],
            "seed": take["seed"],
            "take": take["take"],
            "heard_by_asr": take["heard"],
            "text_match": take["text_match"],
            "speaker_match": take["speaker_match"],
            "f0_hz": take["f0_hz"],
            "reference_f0_hz": anchors[locale],
            "wired": event in book["wired_events"],
            "processing": ["resample-48k", "trim", "highpass", "compress", "normalize", "fade", "vorbis-q3"],
        }
    owns = lambda row: row["category"] == "voice" and row["character_id"] == name
    catalog.replace(manifest, registry, recipe_id, rows, provenance, owns)
    return rows


def changed(registry: dict) -> list[str]:
    stamp = fingerprint()
    stale = []
    for recipe_id in profiles():
        name = recipe_id.split("/", 1)[1]
        mine = [row for key, row in registry.items() if row.get("recipe") == "voice_design/voices.json"
                and key.startswith(spec()["profiles"][name]["prefix"] + "_")]
        if not mine or any(row["recipe_sha256"] != stamp for row in mine):
            stale.append(recipe_id)
    return stale
