"""Repository and cache locations shared by every factory module."""

import os
from pathlib import Path

TOOLS = Path(__file__).resolve().parents[1]
REPO = TOOLS.parents[1]
ASSETS = REPO / "assets/audio"
MANIFEST = ASSETS / "manifest.json"
SOURCES = TOOLS / "provenance/sources.json"
REGISTRY = TOOLS / "provenance/registry.json"

# Local candidates, WAV masters and listening reviews belong outside shipped audio.
CACHE = Path(os.environ.get("TBG_AUDIO_CACHE", Path.home() / ".cache/tbg-audio-factory"))
PREVIEWS = CACHE / "previews"

RATE = 48_000
