"""Repository and cache locations shared by every factory module."""

import os
from pathlib import Path

TOOLS = Path(__file__).resolve().parents[1]
REPO = TOOLS.parents[1]
ASSETS = REPO / "assets/audio"
MANIFEST = ASSETS / "manifest.json"
RECIPES = TOOLS / "recipes"
SOURCES = TOOLS / "provenance/sources.json"
REGISTRY = TOOLS / "provenance/registry.json"

# Raw downloads, model weights and WAV masters never enter Git.
CACHE = Path(os.environ.get("TBG_AUDIO_CACHE", Path.home() / ".cache/tbg-audio-factory"))
RAW = CACHE / "raw"
MASTERS = CACHE / "masters"
PREVIEWS = CACHE / "previews"

RATE = 48_000
