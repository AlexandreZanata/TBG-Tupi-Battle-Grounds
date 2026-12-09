"""Render and check creature cues in a staging workspace."""

import hashlib
from functools import lru_cache
from pathlib import Path
from tempfile import TemporaryDirectory

import numpy as np

from factory.paths import RATE, TOOLS
from processing import dsp, encode
from procedural import quality, specs, store
from . import catalogue, creatures

SOURCES = (
    "game_bank/catalogue.py", "game_bank/cue_plan.py", "game_bank/rendering.py", "game_bank/creatures.py",
    "game_bank/creature_profiles.json", "game_bank/creature_voices.py", "game_bank/creature_foley.py",
    "game_bank/vocal_gestures.py", "game_bank/crest_voice.py", "game_bank/horned_voice.py",
    "procedural/voice.py", "procedural/dsp.py", "procedural/effects.py",
    "procedural/effect_environment.py", "procedural/profiles/pilot_species.json",
    "procedural/quality.py", "procedural/store.py", "processing/dsp.py", "processing/encode.py",
)


def digest(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


@lru_cache(maxsize=1)
def code_hashes() -> dict:
    return {f"tools/audio/{path}": digest(TOOLS / path) for path in SOURCES}


def _encode(master: np.ndarray, path: Path) -> tuple[float, dict, float]:
    error = None
    for compression in (specs.OGG_QUALITY, 9., 10.):
        encode.write_ogg(path, master, compression)
        try:
            verified = store._validate_codec(path, master, 1, False)
        except ValueError as exc:
            error = exc
        else:
            return compression, verified["decode"], verified["codec_snr_db"]
    raise ValueError(f"Ogg failed validation at maximum encoding quality: {error}")


def render(row: dict, out: Path) -> tuple[dict, bool]:
    path = out / "audio" / row["path"]
    receipt = out / "receipts" / f"{row['id']}.json"
    seed = catalogue.seed_for(row["id"])
    configuration = {
        "cue": row,
        "seed": seed,
        "recipe_version": catalogue.VERSION,
        "source_hashes": code_hashes(),
        "dependencies": specs.dependencies(),
        "mastering": {"version": quality.MASTER_VERSION, "peak_limit_dbtp": quality.PEAK_LIMIT,
                      "target_lufs_m": row["lufs_m"], "initial_vorbis_quality": specs.OGG_QUALITY},
    }
    fingerprint = specs.fingerprint(configuration)
    if receipt.is_file() and path.is_file():
        previous = catalogue.read(receipt)
        if previous["recipe_sha256"] == fingerprint and previous["sha256"] == digest(path):
            return previous, True

    generated = creatures.render(row, seed, RATE)
    category = "footsteps" if row.get("class") == "footstep" else "vocal"
    mastered = quality.master(generated, 1, category, False)
    gain = min(row["lufs_m"] - dsp.loudness(mastered),
               quality.PEAK_LIMIT - dsp.db(quality.true_peak(mastered)))
    mastered = dsp.gain(mastered, gain)
    metrics = quality.metrics(mastered, False)
    quality.enforce(metrics, "PCM24 master", False)
    with TemporaryDirectory(prefix=".cue-", dir=out) as temporary:
        staging = Path(temporary)
        ogg, wav = staging / "cue.ogg", staging / "master.wav"
        encode.write_master(wav, mastered)
        compression, decoded, ratio = _encode(mastered, ogg)
        result = {
            "id": row["id"],
            "origin": catalogue.ORIGIN,
            "generator": "creature-bank",
            "recipe_version": catalogue.VERSION,
            "recipe_sha256": fingerprint,
            "source_hashes": configuration["source_hashes"],
            "dependencies": configuration["dependencies"],
            "seed": seed,
            "sources": [],
            "external_samples": [],
            "ai_models": [],
            "game_input": {"duration_s": row["duration_s"], "lufs_m": row["lufs_m"]},
            "sha256": digest(ogg),
            "master_sha256": digest(wav),
            "ogg_bytes": ogg.stat().st_size,
            "duration_s": len(mastered) / RATE,
            "processing": {**configuration["mastering"], "vorbis_quality": compression,
                           "codec_snr_db": ratio, "channels": 1, "sample_rate": RATE,
                           "metrics": metrics, "decode": decoded},
        }
        path.parent.mkdir(parents=True, exist_ok=True)
        ogg.replace(path)
        candidate = staging / "receipt.json"
        catalogue.write(candidate, result)
        receipt.parent.mkdir(parents=True, exist_ok=True)
        candidate.replace(receipt)
    return result, False
