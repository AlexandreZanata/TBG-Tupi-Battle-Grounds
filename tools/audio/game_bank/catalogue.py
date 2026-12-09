"""Read the schema-2 creature cue grid and retain all fields used by the mixer."""

import hashlib
import json
import math
from pathlib import Path, PurePosixPath
import re

from factory import catalog
from factory.paths import RATE
from . import cue_plan

VERSION = 1
PREFIX = "sfx/creatures/"
ORIGIN = "procedural_synthesis"
MODE = f"factory:procedural-v3/creature-bank@v{VERSION}"
MUTABLE = {"duration_s", "sha256", "size_bytes", "rms_db", "peak_db", "lufs_m", "generator_mode"}
NAME = re.compile(r"[a-z0-9_-]+")


def read(path: Path):
    return json.loads(path.read_text(encoding="utf-8"))


def write(path: Path, data) -> None:
    path.write_text(json.dumps(data, ensure_ascii=False, indent=2, allow_nan=False) + "\n",
                    encoding="utf-8")


def runtime_key(row: dict) -> dict:
    return {field: value for field, value in row.items() if field not in MUTABLE}


def is_creature(row: dict) -> bool:
    return row["path"].startswith(PREFIX)


def game_inputs() -> tuple[dict, dict, list[dict]]:
    manifest, registry = catalog.load_manifest(), catalog.load_registry()
    entries = manifest["assets"]
    if manifest["schema_version"] != 2 or not entries:
        raise ValueError("expected a nonempty schema-2 game manifest")
    cue_plan.extend(entries, registry, profiles())
    ids, names = ({row[key] for row in entries} for key in ("id", "path"))
    if len(ids) != len(entries) or len(names) != len(entries) or ids != registry.keys():
        raise ValueError("the manifest and provenance must cover the same unique cues")
    inputs = []
    for row in entries:
        if not is_creature(row):
            continue
        path = PurePosixPath(row["path"])
        if (path.parent.as_posix() != PREFIX.rstrip("/") or path.suffix != ".ogg"
                or not NAME.fullmatch(path.stem) or not NAME.fullmatch(row["id"])):
            raise ValueError(f"invalid creature asset path {row['path']!r}")
        if row["sample_rate"] != RATE or row["channels"] != 1:
            raise ValueError(f"invalid creature audio format for {row['id']}")
        previous = registry[row["id"]].get("game_input", {})
        duration = float(previous.get("duration_s", row["duration_s"]))
        loudness = float(previous.get("lufs_m", row["lufs_m"]))
        if not .05 <= duration <= 30. or not math.isfinite(loudness):
            raise ValueError(f"invalid cue length or level for {row['id']}")
        inputs.append({**runtime_key(row), "duration_s": duration, "lufs_m": loudness})
    if not inputs:
        raise ValueError("no creature cues found in the game manifest")
    return manifest, registry, inputs


def profiles() -> dict:
    """The creature profiles; read here so planning does not import the synthesis stack."""
    return read(Path(__file__).with_name("creature_profiles.json"))["species"]


def seed_for(identifier: str) -> int:
    return int.from_bytes(hashlib.sha256(("origins-audio-v3:" + identifier).encode("utf-8")).digest()[:4],
                          "big")
