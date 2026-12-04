"""Turn sound-design recipes into game files, manifest rows and provenance records."""

import hashlib
import json
from pathlib import Path

import numpy as np

from factory import catalog
from factory.paths import ASSETS, MASTERS, RATE, RECIPES, TOOLS
from processing import dsp, encode
from providers import library
from sound_design import render

# Bump when processors change so `build --changed` renders affected cues again.
PIPELINE_VERSION = 2


# Vorbis quality 4 is transparent for short mono effects and keeps the package small.
# A recipe or cue may set `quality` lower for diffuse textures such as spot ambience.
SFX_QUALITY = 4.0


def recipe_files() -> dict[str, Path]:
    found = {}
    for path in sorted(RECIPES.rglob("*.json")):
        found[json.loads(path.read_text())["id"]] = path
    return found


def fingerprint(path: Path) -> str:
    digest = hashlib.sha256(path.read_bytes())
    digest.update(str(PIPELINE_VERSION).encode())
    return digest.hexdigest()


def _slug(text: str) -> str:
    return text.replace("-", "_")


def _profiles(recipe: dict) -> list[dict]:
    base = {"entity_key": recipe["entity_key"], "shift_st": 0.0, "gain": 1.0, "events": None}
    return [base] + [{**base, **extra} for extra in recipe.get("profiles", [])]


def _bed(recipe_id: str, path: Path, recipe: dict, manifest: dict, registry: dict) -> list[dict]:
    """Render one regional ambience loop."""
    from sound_design import beds

    sources = library.sources()
    audio = beds.render(recipe)
    relative = recipe["path"]
    data = encode.write_ogg(ASSETS / relative, audio, quality=recipe.get("quality", 2.5))
    mono = audio.mean(axis=1)
    row = {
        "id": f"ambient_{_slug(recipe['region_key'])}",
        "path": relative,
        "category": "ambient",
        "entity_key": "",
        "event": "loop",
        "locale": "",
        "character_id": "",
        "region_key": recipe["region_key"],
        "duration_s": round(len(audio) / RATE, 3),
        "sample_rate": RATE,
        "channels": 2,
        "rms_db": round(dsp.db(float(np.sqrt(np.mean(mono**2)))), 1),
        "peak_db": round(dsp.db(float(np.abs(audio).max())), 1),
        "lufs_m": round(dsp.loudness(mono, 3000.0), 1),
        "size_bytes": len(data),
        "sha256": hashlib.sha256(data).hexdigest(),
        "generator_mode": f"factory:{recipe_id}@v{recipe['version']}",
    }
    used = sorted({layer["src"] for layer in recipe["layers"]})
    provenance = {row["id"]: {
        "recipe": str(path.relative_to(TOOLS)),
        "recipe_version": recipe["version"],
        "recipe_sha256": fingerprint(path),
        "origin": "licensed field recordings layered into a seamless loop by the TBG Audio Factory",
        "sources": [{"key": key, "license": sources[key]["license"], "author": sources[key]["author"],
                     "title": sources[key]["title"]} for key in used],
        "model": None,
        "prompt": None,
        "processing": ["layer", "loop-crossfade", "normalize", "vorbis-stereo"],
    }}
    owns = lambda old: old["category"] == "ambient" and old.get("region_key") == recipe["region_key"]
    catalog.replace(manifest, registry, recipe_id, [row], provenance, owns)
    return [row]


def build(recipe_id: str, manifest: dict, registry: dict) -> list[dict]:
    """Render every cue variant of one recipe and install the results."""
    path = recipe_files()[recipe_id]
    recipe = json.loads(path.read_text())
    if recipe.get("kind") == "bed":
        return _bed(recipe_id, path, recipe, manifest, registry)
    sources = library.sources()
    stamp = fingerprint(path)
    rows, provenance, pairs = [], {}, set()
    for profile in _profiles(recipe):
        entity = profile["entity_key"]
        for cue in recipe["cues"]:
            if profile["events"] is not None and cue["event"] not in profile["events"]:
                continue
            surface = cue.get("surface", "")
            pairs.add((entity, cue["event"], surface))
            stem = "_".join(part for part in (_slug(entity), cue["event"], surface) if part)
            for variant in range(cue.get("variants", 1)):
                audio = render.render_variant(recipe_id, cue, variant, profile["shift_st"])
                name = f"{stem}_{variant + 1:02d}"
                relative = f"{recipe['dir']}/{name}.ogg"
                quality = float(cue.get("quality", recipe.get("quality", SFX_QUALITY)))
                encode.write_master(MASTERS / recipe["dir"] / f"{name}.wav", audio)
                data = encode.write_ogg(ASSETS / relative, audio, quality=quality)
                measured = dsp.stats(encode.read_ogg(ASSETS / relative))
                row = {
                    "id": f"sfx_{name}",
                    "path": relative,
                    "category": "sfx",
                    "class": cue.get("class", recipe["class"]),
                    "entity_key": entity,
                    "event": cue["event"],
                    "locale": "",
                    "character_id": "",
                    "region_key": "",
                    "duration_s": measured["duration_s"],
                    "sample_rate": RATE,
                    "channels": 1,
                    "rms_db": measured["rms_db"],
                    "peak_db": measured["peak_db"],
                    "lufs_m": measured["lufs_m"],
                    "size_bytes": len(data),
                    "sha256": hashlib.sha256(data).hexdigest(),
                    "generator_mode": f"factory:{recipe_id}@v{recipe['version']}",
                }
                if surface:
                    row["surface"] = surface
                gain = round(cue.get("gain", 1.0) * profile["gain"], 3)
                if gain != 1.0:
                    row["gain"] = gain
                for key in ("max_distance_m", "priority"):
                    if key in cue:
                        row[key] = cue[key]
                rows.append(row)
                used = sorted({layer["src"] for layer in cue["layers"] if "src" in layer})
                provenance[row["id"]] = {
                    "recipe": str(path.relative_to(TOOLS)),
                    "recipe_version": recipe["version"],
                    "recipe_sha256": stamp,
                    "variant": variant + 1,
                    "shift_st": profile["shift_st"],
                    "origin": "licensed recordings and synthesis layers, edited by the TBG Audio Factory",
                    "sources": [
                        {"key": key, "license": sources[key]["license"], "author": sources[key]["author"],
                         "title": sources[key]["title"]}
                        for key in used
                    ],
                    "synth_layers": sorted({layer["synth"] for layer in cue["layers"] if "synth" in layer}),
                    "model": None,
                    "prompt": None,
                    "processing": sorted(
                        {step["op"] for layer in cue["layers"] for step in layer.get("pre", []) + layer.get("ops", [])}
                        | {step["op"] for step in cue.get("chain", [])}
                        | {"varispeed", "mix", "normalize", "fade", f"vorbis-q{quality:g}"}
                    ),
                }
    # A recipe may retire legacy cues it does not replace, such as an attack for a passive animal.
    pairs.update((entity, event, "") for entity, event in recipe.get("retire", []))
    owns = lambda row: row["category"] == "sfx" and (row["entity_key"], row["event"], row.get("surface", "")) in pairs
    catalog.replace(manifest, registry, recipe_id, rows, provenance, owns)
    return rows


def changed(registry: dict) -> list[str]:
    """Recipes whose file or pipeline differs from what produced the installed cues."""
    stale = []
    for recipe_id, path in recipe_files().items():
        stamp = fingerprint(path)
        mine = [row for row in registry.values() if row.get("recipe") == str(path.relative_to(TOOLS))]
        if not mine or any(row["recipe_sha256"] != stamp for row in mine):
            stale.append(recipe_id)
    return stale
