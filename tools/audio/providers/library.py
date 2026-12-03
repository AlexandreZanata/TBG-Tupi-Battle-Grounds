"""Licensed recording library: pinned downloads with author, licence and content hash."""

import hashlib
import json
import subprocess

import numpy as np

from factory.paths import RATE, RAW, SOURCES
from providers import freesound

SPDX = {
    "https://creativecommons.org/publicdomain/zero/1.0/": "CC0-1.0",
    "http://creativecommons.org/publicdomain/zero/1.0/": "CC0-1.0",
    "https://creativecommons.org/licenses/by/4.0/": "CC-BY-4.0",
    "https://creativecommons.org/licenses/by/3.0/": "CC-BY-3.0",
}


def sources() -> dict:
    return json.loads(SOURCES.read_text()) if SOURCES.exists() else {}


def _save(entries: dict) -> None:
    SOURCES.parent.mkdir(parents=True, exist_ok=True)
    SOURCES.write_text(json.dumps(dict(sorted(entries.items())), indent=2, ensure_ascii=False) + "\n")


def add_freesound(hit: dict, note: str = "") -> str:
    """Pin one Freesound hit. Only CC0 and CC BY recordings are accepted."""
    key = f"fs_{hit['id']}"
    entries = sources()
    if key in entries and (RAW / f"{key}.ogg").exists():
        return key
    page = freesound.describe(hit["id"], hit["author"])
    licence = SPDX.get(page["license_url"])
    if licence is None:
        raise ValueError(f"{key}: licence {page['license_url']!r} is not redistributable here")
    data = freesound.fetch(hit["preview"])
    RAW.mkdir(parents=True, exist_ok=True)
    (RAW / f"{key}.ogg").write_bytes(data)
    entries[key] = {
        "provider": "freesound",
        "sound_id": hit["id"],
        "title": hit["title"],
        "author": hit["author"],
        "license": licence,
        "license_url": page["license_url"],
        "page": page["page"],
        "url": hit["preview"],
        "format": "Freesound HQ preview (Ogg Vorbis) of the original upload",
        "sha256": hashlib.sha256(data).hexdigest(),
        "tags": page["tags"][:12],
        "description": page["description"],
        "note": note,
    }
    _save(entries)
    return key


def path(key: str):
    """Return the cached file, downloading it again when the cache was cleared."""
    entry = sources()[key]
    target = RAW / f"{key}.ogg"
    if not target.exists():
        RAW.mkdir(parents=True, exist_ok=True)
        target.write_bytes(freesound.fetch(entry["url"]))
    digest = hashlib.sha256(target.read_bytes()).hexdigest()
    if digest != entry["sha256"]:
        raise ValueError(f"{key}: cached file hash {digest[:12]} differs from the pinned source")
    return target


def load(key: str, channels: int = 1) -> np.ndarray:
    """Decode a pinned recording at the factory rate: mono samples, or frames by channel."""
    raw = subprocess.run(
        ["ffmpeg", "-v", "error", "-i", str(path(key)), "-ac", str(channels), "-ar", str(RATE), "-f", "f32le", "-"],
        check=True,
        capture_output=True,
    ).stdout
    audio = np.frombuffer(raw, dtype=np.float32).astype(np.float64)
    return audio if channels == 1 else audio.reshape(-1, channels)
