"""Resolve the offline pilot catalogue and each candidate's reproducible synthesis inputs."""

import hashlib
import json
import subprocess
from dataclasses import asdict, dataclass
from functools import lru_cache
import platform

import numpy as np
import scipy

from factory import catalog
from factory.paths import ASSETS, RATE, REPO, TOOLS
from procedural import effects, quality, voice

PRIMARY_SEED = 481209
SOURCE = "procedural_synthesis"
CODEC = "vorbis"
OGG_QUALITY = 8.0

BASELINES = {
    "austroraptor": "sfx/creatures/austroraptor_call_01.ogg",
    "carnotaurus": "sfx/creatures/carnotaurus_call_01.ogg",
    "aucasaurus": "sfx/creatures/aucasaurus_call_01.ogg",
    "gasparinisaura": "sfx/creatures/gasparinisaura_call_01.ogg",
    "confuciusornis": "sfx/fauna/ambient_confuciusornis_call_01.ogg",
    "frog": "sfx/fauna/ambient_frog_croak_01.ogg",
    "dragonfly": "sfx/fauna/ambient_dragonfly_buzz_01.ogg",
    "dinosaur_dirt_step": "sfx/creatures/forest_creature_step_01.ogg",
    "crossbow_shot": "sfx/weapons/besta_tupi_shot_01.ogg",
}


@dataclass(frozen=True)
class Candidate:
    kind: str
    target: str
    behavior: str
    method: str
    seed: int


def methods_for(kind: str) -> tuple[str, ...]:
    if kind == "effect":
        return effects.EFFECT_METHODS
    return tuple(voice.METHODS)


def plan(family: str, selection: str, *, behavior: str | None = None, method: str | None = None,
         seeds: tuple[int, ...] = (PRIMARY_SEED,), primary_only: bool = False) -> list[Candidate]:
    if family == "species":
        choices = {key: events for key, events in voice.SPECIES.items() if selection in ("all", key)}
    else:
        choices = {key: ("",) for key, profile in effects.EFFECTS.items()
                   if selection in ("all", key, profile.category)}
    if family == "species" and selection == "all" and method == voice.SOUNDGEN_METHOD:
        choices = {key: events for key, events in choices.items() if key in voice.SOUNDGEN_SPECIES}
    if not choices:
        raise ValueError(f"unknown pilot {family} selection {selection!r}")
    methods = (method,) if method else methods_for(family)
    valid_methods = methods_for(family)
    if family == "species":
        valid_methods += (voice.SOUNDGEN_METHOD,)
    if set(methods) - set(valid_methods):
        raise ValueError(f"invalid {family} method, choose from {', '.join(valid_methods)}")
    result = []
    for target, events in choices.items():
        selected = (behavior,) if behavior else events[:1] if primary_only else events
        result.extend(Candidate(family, target, event, technique, seed)
                      for event in selected if event in events for technique in methods for seed in seeds)
    if not result:
        raise ValueError(f"no {family} candidate for behavior {behavior!r}")
    return result


def build_plan() -> list[Candidate]:
    return plan("species", "all", primary_only=True) + plan("effect", "all", primary_only=True)


def validate_selection(spec: Candidate) -> None:
    if type(spec.seed) is not int or not 0 <= spec.seed <= 2**32 - 1:
        raise ValueError("seed must be an unsigned 32-bit integer")
    if spec.kind == "species":
        events = voice.SPECIES.get(spec.target, ())
        methods = tuple(voice.METHODS) + (voice.SOUNDGEN_METHOD,)
    elif spec.kind == "effect":
        events = ("",) if spec.target in effects.EFFECTS else ()
        methods = effects.EFFECT_METHODS
    else:
        raise ValueError("unknown pilot candidate kind")
    if spec.kind == "species" and spec.method == voice.SOUNDGEN_METHOD and spec.target not in voice.SOUNDGEN_SPECIES:
        raise ValueError(f"Soundgen is available for vocal species, excluding {spec.target!r}")
    if spec.behavior not in events or spec.method not in methods:
        raise ValueError("unknown candidate target, behavior or synthesis method")


@lru_cache(maxsize=1)
def dependencies() -> dict:
    ffmpeg = subprocess.check_output(["ffmpeg", "-version"], text=True, timeout=10).splitlines()[0]
    return {
        "Python": platform.python_version(),
        "NumPy": np.__version__,
        "SciPy": scipy.__version__,
        "FFmpeg": ffmpeg,
        "platform": f"{platform.system()} {platform.machine()}",
    }


def _source_hashes(spec: Candidate) -> dict[str, str]:
    names = ["processing/dsp.py", "processing/encode.py", "procedural/quality.py"]
    if spec.kind == "species":
        names += ["procedural/dsp.py", "procedural/voice.py"]
        if spec.method == voice.SOUNDGEN_METHOD:
            names += ["procedural/soundgen.py"]
    else:
        names += ["procedural/effects.py", "procedural/effect_environment.py"]
    return {f"tools/audio/{name}": hashlib.sha256((TOOLS / name).read_bytes()).hexdigest()
            for name in names}


def configuration(spec: Candidate) -> dict:
    validate_selection(spec)
    versions = dict(dependencies())
    licenses = {
        "Python": "PSF-2.0",
        "NumPy": "BSD-3-Clause",
        "SciPy": "BSD-3-Clause",
        "FFmpeg": "LGPL/GPL according to local build configuration",
    }
    methods = methods_for(spec.kind)
    if spec.kind == "species":
        profile = voice.PROFILES[spec.target]
        category = "fauna" if profile["family"] in ("bird", "amphibian", "wing_insect") else "vocal"
        if spec.method == voice.SOUNDGEN_METHOD:
            from procedural.soundgen import soundgen_dependencies

            extra = soundgen_dependencies()
            if extra is None:
                raise ValueError("Soundgen requires a locally installed Rscript and R soundgen package")
            versions.update(extra)
            licenses.update({"R": "GPL-2.0-or-later", "Soundgen": "GPL-2.0-or-later"})
            methods += (voice.SOUNDGEN_METHOD,)
        algorithm_version, channels, loop = voice.ALGORITHM_VERSION, 1, False
    else:
        profile = asdict(effects.EFFECTS[spec.target])
        category = profile["category"]
        algorithm_version, channels, loop = effects.EFFECT_VERSION, profile["channels"], profile["loop"]
    baseline = BASELINES.get(spec.target)
    if spec.kind == "species" and spec.behavior != voice.SPECIES[spec.target][0]:
        baseline = None
    return {
        **asdict(spec),
        "profile": profile,
        "profile_version": profile.get("version", 1),
        "behavior_profile": voice.BEHAVIORS[spec.behavior] if spec.kind == "species" else None,
        "algorithm_version": algorithm_version,
        "generator": f"{spec.kind}/{spec.method}",
        "methods": list(methods),
        "sample_rate": RATE,
        "category": category,
        "channels": channels,
        "loop": loop,
        "source": SOURCE,
        "external_samples": [],
        "ai_models": [],
        "dependencies": versions,
        "licensing": {"assets": "project policy", "offline_tools": licenses,
                      "audit": "docs/audio/PROVENANCE.md"},
        "source_hashes": _source_hashes(spec),
        "mastering": {
            "version": quality.MASTER_VERSION,
            "target_lufs_m": quality.TARGET_LUFS_M[category],
            "peak_ceiling_dbtp": quality.PEAK_LIMIT,
            "codec": CODEC,
            "ogg_quality": OGG_QUALITY,
        },
        "baseline_path": baseline if baseline and (ASSETS / baseline).is_file() else None,
    }


def render(spec: Candidate) -> np.ndarray:
    if spec.kind == "species":
        return voice.render_species(spec.target, spec.behavior, spec.seed, spec.method, RATE)
    return effects.render_effect(spec.target, spec.seed, spec.method, RATE)


def fingerprint(config: dict) -> str:
    canonical = json.dumps(config, ensure_ascii=True, sort_keys=True, separators=(",", ":"), allow_nan=False)
    return hashlib.sha256(canonical.encode("ascii")).hexdigest()


def game_wildlife() -> list[str]:
    """Read region-linked content, including fauna outside the creature manifest namespace."""
    catalogue = json.loads((REPO / "content/catalog.json").read_text(encoding="utf-8"))
    keys: set[str] = set()
    for item in catalogue["entries"]:
        if item["kind"] == "creature":
            keys.add(item["id"])
        if item["kind"] == "region":
            region = json.loads((REPO / "content" / item["path"]).read_text(encoding="utf-8"))
            keys.update(entity["id"] for entity in region.get("species", []))
    for cue in catalog.load_manifest()["assets"]:
        if cue["path"].startswith(("sfx/creatures/", "sfx/fauna/")) and cue["entity_key"]:
            keys.add(cue["entity_key"].removeprefix("ambient-"))
    return sorted(keys)
