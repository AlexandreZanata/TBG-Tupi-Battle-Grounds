"""Stage, verify and install the native creature audio subset."""

from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
import shutil
from tempfile import TemporaryDirectory

from factory.paths import ASSETS, REGISTRY
from procedural import store
from . import catalogue, rendering


def build(out: Path, jobs: int) -> tuple[int, int]:
    root = store.workspace(out)
    root.mkdir(parents=True, exist_ok=True)
    manifest, registry, inputs = catalogue.game_inputs()
    failures = []

    def job(row):
        try:
            return rendering.render(row, root)
        except (ValueError, OSError, RuntimeError) as error:
            return row["id"], error

    revised = {}
    cached = 0
    with ThreadPoolExecutor(max_workers=jobs) as workers:
        for index, (receipt, reused) in enumerate(workers.map(job, inputs), 1):
            if isinstance(reused, Exception):
                failures.append(f"{receipt}: {reused}")
            else:
                revised[receipt["id"]] = receipt
                cached += int(reused)
            if index % 100 == 0:
                print(f"{index}/{len(inputs)} creature cues processed", flush=True)
    if failures:
        raise ValueError("Creature encoding failed:\n  " + "\n  ".join(failures))

    for row in manifest["assets"]:
        if row["id"] not in revised:
            continue
        receipt = revised[row["id"]]
        wave = receipt["processing"]["metrics"]
        row.update(duration_s=receipt["duration_s"], size_bytes=receipt["ogg_bytes"],
                   sha256=receipt["sha256"], peak_db=wave["peak_dbfs"], lufs_m=wave["lufs_m_max"],
                   rms_db=wave["rms_dbfs"], generator_mode=catalogue.MODE)
    registry.update(revised)
    catalogue.write(root / "audio/manifest.json", manifest)
    catalogue.write(root / "registry.json", registry)
    verify(root)
    return len(revised), cached


def verify(out: Path) -> tuple[int, int]:
    root = store.workspace(out)
    manifest, registry, _ = catalogue.game_inputs()
    candidate = catalogue.read(root / "audio/manifest.json")
    provenance = catalogue.read(root / "registry.json")
    rows = candidate["assets"]
    baseline = manifest["assets"]
    if candidate["schema_version"] != manifest["schema_version"]:
        raise ValueError("manifest schema changed")
    if list(map(catalogue.runtime_key, rows)) != list(map(catalogue.runtime_key, baseline)):
        raise ValueError("runtime cue routing or order changed")
    if provenance.keys() != registry.keys():
        raise ValueError("registry coverage changed")
    new_paths = set()
    unchanged = 0
    for old, row in zip(baseline, rows, strict=True):
        identifier = row["id"]
        if catalogue.is_creature(row):
            relative = Path(row["path"])
            path = root / "audio" / relative
            receipt = provenance[identifier]
            if (row["generator_mode"] != catalogue.MODE or receipt["origin"] != catalogue.ORIGIN
                    or receipt["external_samples"] or receipt["ai_models"] or receipt["sources"]
                    or row["sha256"] != receipt["sha256"] or rendering.digest(path) != row["sha256"]
                    or row["size_bytes"] != path.stat().st_size):
                raise ValueError(f"invalid authored creature cue {identifier}")
            new_paths.add(relative)
        else:
            path = ASSETS / row["path"]
            if old != row or registry[identifier] != provenance[identifier] or rendering.digest(path) != row["sha256"]:
                raise ValueError(f"out-of-scope audio changed: {identifier}")
            unchanged += 1
    found = {path.relative_to(root / "audio")
             for path in (root / "audio" / catalogue.PREFIX).glob("*.ogg")}
    if found != new_paths:
        raise ValueError("staged creature asset files differ from the manifest")
    return len(new_paths), unchanged


def install(out: Path) -> tuple[int, int]:
    root = store.workspace(out)
    counts = verify(root)
    live = ASSETS / catalogue.PREFIX
    with TemporaryDirectory(prefix=".creature-install-", dir=ASSETS) as audio_temp:
        with TemporaryDirectory(prefix=".registry-install-", dir=REGISTRY.parent) as registry_temp:
            audio_stage, registry_stage = Path(audio_temp), Path(registry_temp)
            old_manifest = ASSETS / "manifest.json"
            next_manifest = audio_stage / "manifest.json"
            next_registry = registry_stage / "registry.json"
            backup_audio = audio_stage / "previous"
            backup_manifest = audio_stage / "previous-manifest.json"
            new_audio = audio_stage / "creatures"
            shutil.copytree(root / "audio" / catalogue.PREFIX, new_audio)
            shutil.copyfile(root / "audio/manifest.json", next_manifest)
            shutil.copyfile(root / "registry.json", next_registry)
            shutil.copyfile(old_manifest, backup_manifest)
            live.rename(backup_audio)
            try:
                new_audio.rename(live)
                next_manifest.replace(old_manifest)
                next_registry.replace(REGISTRY)
            except OSError:
                if live.exists():
                    live.rename(new_audio)
                backup_audio.rename(live)
                backup_manifest.replace(old_manifest)
                raise
    return counts
