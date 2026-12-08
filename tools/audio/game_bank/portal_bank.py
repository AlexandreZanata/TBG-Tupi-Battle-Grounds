"""Stage, verify and install appended procedural cue families.

Two families use this framework: the ADR-0061 ancestral gateway cues (``portal``) and the
far-biome ambient fauna voices (``fauna``). A family is a set of new cues appended to the
schema-2 manifest. A build renders every cue
into `<out>/<family>/` with its receipt and manifest row; verification re-reads the staged
files and checks that every other shipped cue still matches its manifest hash; installation
replaces only the rows, receipts and files of the family.
"""

from concurrent.futures import ThreadPoolExecutor
from dataclasses import dataclass
from pathlib import Path
import shutil
from tempfile import TemporaryDirectory

import numpy as np
from scipy import signal

from factory import catalog
from factory.paths import ASSETS, RATE, REGISTRY, SOURCES, TOOLS
from processing import dsp, encode
from procedural import quality, specs, store
from . import ambient_fauna, ancestral_portal, catalogue, loop_synth, rendering

VERSION = 1
MUTABLE = catalogue.MUTABLE
COMMON_SOURCES = (
    "game_bank/portal_bank.py", "game_bank/catalogue.py", "game_bank/loop_synth.py",
    "procedural/dsp.py", "procedural/effects.py", "procedural/effect_environment.py",
    "procedural/quality.py", "procedural/store.py", "processing/dsp.py", "processing/encode.py",
)


@dataclass(frozen=True)
class Cue:
    row: dict
    synth: object
    loop: bool
    target: float  # max-momentary LUFS
    ceiling_dbtp: float


@dataclass(frozen=True)
class Family:
    name: str
    generator: str
    prefix: str
    sources: tuple

    @property
    def mode(self) -> str:
        return f"factory:procedural-v3/{self.generator}@v{VERSION}"


PORTAL = Family("portal", "ancestral-portal", "sfx/portal/", ("game_bank/ancestral_portal.py",))
FAUNA = Family("fauna", "ambient-fauna", "sfx/fauna/", ("game_bank/ambient_fauna.py",))
FAMILIES = {family.name: family for family in (PORTAL, FAUNA)}


def _row(family: Family, identifier: str, seconds: float, channels: int, stem: str = "",
         **routing) -> dict:
    """A manifest row in the field order of the existing rows of the same category."""
    row = {"id": identifier, "path": f"{family.prefix}{stem or identifier}.ogg",
           "category": routing.pop("category")}
    if "class" in routing:
        row["class"] = routing.pop("class")
    row.update(entity_key=routing.pop("entity_key"), event=routing.pop("event"), locale="",
               character_id="", region_key=routing.pop("region_key"), duration_s=seconds,
               sample_rate=RATE, channels=channels, rms_db=0.0, peak_db=0.0, lufs_m=0.0,
               size_bytes=0, sha256="", generator_mode=family.mode)
    return row | routing


def cues(family: Family) -> list[Cue]:
    if family is FAUNA:
        # Ambient fauna follow the legacy `sfx_<stem>` ids of the forest ambient cues.
        return [Cue(_row(family, f"sfx_{stem}", seconds, 1, stem, category="sfx",
                         **{"class": "creature"}, entity_key=entity, event=event, region_key="",
                         max_distance_m=distance, priority=priority),
                    synth, False, lufs, quality.PEAK_LIMIT)
                for stem, entity, event, synth, seconds, lufs, distance, priority in ambient_fauna.CUES]
    return [Cue(_row(family, identifier, seconds, 1, category="sfx", **{"class": "creature"},
                     entity_key="ancestral-portal", event=event, region_key=region,
                     max_distance_m=distance, priority=priority),
                synth, loop, lufs, quality.PEAK_LIMIT)
            for identifier, event, region, synth, seconds, loop, lufs, distance, priority
            in ancestral_portal.CUES]


def mean_loudness(audio: np.ndarray) -> float:
    """Ungated K-weighted mean power over the whole loop (BS.1770 filters, channels summed)."""
    weighted = signal.sosfilt(dsp.K_HIGH, signal.sosfilt(dsp.K_SHELF, audio, axis=0), axis=0)
    power = weighted**2 if audio.ndim == 1 else (weighted**2).sum(axis=1)
    return -0.691 + 10.0 * np.log10(max(float(power.mean()), dsp.EPS))


def _hashes(family: Family) -> dict:
    return {f"tools/audio/{path}": rendering.digest(TOOLS / path)
            for path in COMMON_SOURCES + family.sources}


def _encode(master: np.ndarray, path: Path, channels: int, loop: bool) -> tuple[float, dict, float]:
    error = None
    for compression in (specs.OGG_QUALITY, 9.0, 10.0):
        encode.write_ogg(path, master, compression)
        try:
            verified = store._validate_codec(path, master, channels, loop)
        except ValueError as exc:
            error = exc
        else:
            return compression, verified["decode"], verified["codec_snr_db"]
    raise ValueError(f"Ogg failed validation at maximum encoding quality: {error}")


def render(family: Family, cue: Cue, root: Path) -> tuple[dict, bool]:
    row, channels = cue.row, cue.row["channels"]
    path = root / "audio" / row["path"]
    receipt_path = root / "receipts" / f"{row['id']}.json"
    seed = catalogue.seed_for(row["id"])
    level = {"target_lufs_m": cue.target}
    configuration = {
        "cue": row, "seed": seed, "loop": cue.loop, "recipe_version": VERSION,
        "source_hashes": _hashes(family), "dependencies": specs.dependencies(),
        "mastering": {"version": quality.MASTER_VERSION, "peak_ceiling_dbtp": cue.ceiling_dbtp,
                      "initial_vorbis_quality": specs.OGG_QUALITY, **level},
    }
    fingerprint = specs.fingerprint(configuration)
    if receipt_path.is_file() and path.is_file():
        previous = catalogue.read(receipt_path)
        if previous["recipe_sha256"] == fingerprint and previous["sha256"] == rendering.digest(path):
            return previous, True

    rng = np.random.default_rng(seed)
    time = np.arange(round(row["duration_s"] * RATE)) / RATE
    mastered = quality.master(cue.synth(time, RATE, rng), channels, "weather", cue.loop)
    wanted = cue.target - dsp.loudness(mastered)
    mastered = dsp.gain(mastered, min(wanted, cue.ceiling_dbtp - dsp.db(quality.true_peak(mastered, cue.loop))))
    rotation = loop_synth.best_seam(mastered, RATE) if cue.loop else 0
    mastered = np.roll(mastered, -rotation, axis=0)
    metrics = quality.metrics(mastered, cue.loop)
    quality.enforce(metrics, f"{row['id']} PCM24 master", cue.loop)
    with TemporaryDirectory(prefix=".cue-", dir=root) as temporary:
        staging = Path(temporary)
        ogg, wav = staging / "cue.ogg", staging / "master.wav"
        encode.write_master(wav, mastered)
        compression, decoded, ratio = _encode(mastered, ogg, channels, cue.loop)
        result = {
            "id": row["id"], "origin": catalogue.ORIGIN, "generator": family.generator,
            "recipe_version": VERSION, "recipe_sha256": fingerprint,
            "source_hashes": configuration["source_hashes"],
            "dependencies": configuration["dependencies"], "seed": seed, "sources": [],
            "external_samples": [], "ai_models": [], "loop": cue.loop,
            "seam_rotation_frames": int(rotation), "sha256": rendering.digest(ogg),
            "master_sha256": rendering.digest(wav), "ogg_bytes": ogg.stat().st_size,
            "duration_s": len(mastered) / RATE,
            "processing": {**configuration["mastering"], "vorbis_quality": compression,
                           "codec_snr_db": ratio, "channels": channels, "sample_rate": RATE,
                           "mean_lufs": round(mean_loudness(mastered), 3), "metrics": metrics,
                           "decode": decoded},
        }
        path.parent.mkdir(parents=True, exist_ok=True)
        ogg.replace(path)
        receipt_path.parent.mkdir(parents=True, exist_ok=True)
        catalogue.write(receipt_path, result)
    return result, False


def final_row(cue: Cue, receipt: dict) -> dict:
    wave = receipt["processing"]["metrics"]
    return {**cue.row, "duration_s": round(receipt["duration_s"], 3), "size_bytes": receipt["ogg_bytes"],
            "sha256": receipt["sha256"], "peak_db": wave["peak_dbfs"], "lufs_m": wave["lufs_m_max"],
            "rms_db": wave["rms_dbfs"]}


def build(family: Family, out: Path, jobs: int) -> tuple[int, int]:
    root = store.workspace(out) / family.name
    root.mkdir(parents=True, exist_ok=True)
    selected = cues(family)
    with ThreadPoolExecutor(max_workers=jobs) as workers:
        results = list(workers.map(lambda cue: render(family, cue, root), selected))
    rows = [final_row(cue, receipt) for cue, (receipt, _) in zip(selected, results)]
    catalogue.write(root / "rows.json", rows)
    verify(family, out)
    return len(rows), sum(cached for _, cached in results)


def _check_staged(family: Family, root: Path) -> tuple[list[dict], dict]:
    selected = cues(family)
    rows = catalogue.read(root / "rows.json")
    if [catalogue.runtime_key(r) for r in rows] != [catalogue.runtime_key(c.row) for c in selected]:
        raise ValueError(f"{family.name}: staged rows differ from the cue table")
    receipts = {}
    for cue, row in zip(selected, rows):
        identifier = row["id"]
        path = root / "audio" / row["path"]
        receipt = catalogue.read(root / "receipts" / f"{identifier}.json")
        if (receipt["origin"] != catalogue.ORIGIN or receipt["sources"] or receipt["external_samples"]
                or receipt["ai_models"] or row["generator_mode"] != family.mode
                or row != final_row(cue, receipt) or rendering.digest(path) != row["sha256"]
                or path.stat().st_size != row["size_bytes"]):
            raise ValueError(f"invalid staged cue {identifier}")
        decoded = encode.read_ogg(path, row["channels"])
        metrics = quality.metrics(decoded, cue.loop)
        quality.enforce(metrics, f"{identifier} decoded Ogg", cue.loop)
        if metrics["true_peak_dbtp_4x"] > cue.ceiling_dbtp + 0.1:
            raise ValueError(f"{identifier}: true peak above its ceiling")
        if cue.loop and len(decoded) != round(cue.row["duration_s"] * RATE):
            raise ValueError(f"{identifier}: loop length changed in the codec")
        receipts[identifier] = receipt
    found = {p.relative_to(root / "audio").as_posix() for p in (root / "audio").rglob("*.ogg")}
    if found != {row["path"] for row in rows}:
        raise ValueError(f"{family.name}: staged files differ from the staged rows")
    return rows, receipts


def _check_shipped(family: Family, rows: list[dict]) -> int:
    """Every cue outside the family must still match its manifest hash and provenance."""
    manifest, registry = catalog.load_manifest(), catalog.load_registry()
    if manifest["schema_version"] != 2:
        raise ValueError("expected the schema-2 game manifest")
    ids, paths = {r["id"] for r in rows}, {r["path"] for r in rows}
    others = [r for r in manifest["assets"] if r.get("generator_mode") != family.mode]
    preserved = 0
    for row in others:
        if row["id"] in ids or row["path"] in paths:
            raise ValueError(f"{row['id']}: collides with a {family.name} cue")
        if row["id"] not in registry or rendering.digest(ASSETS / row["path"]) != row["sha256"]:
            raise ValueError(f"out-of-scope audio changed: {row['id']}")
        preserved += 1
    return preserved


def verify(family: Family, out: Path) -> tuple[int, int]:
    rows, _ = _check_staged(family, store.workspace(out) / family.name)
    return len(rows), _check_shipped(family, rows)


def install(family: Family, out: Path) -> tuple[int, int]:
    root = store.workspace(out) / family.name
    rows, receipts = _check_staged(family, root)
    preserved = _check_shipped(family, rows)
    manifest, registry = catalogue.read(ASSETS / "manifest.json"), catalogue.read(REGISTRY)
    stale = [r for r in manifest["assets"] if r.get("generator_mode") == family.mode]
    others = [r for r in manifest["assets"] if r.get("generator_mode") != family.mode]
    manifest["assets"] = others + rows
    for row in stale:
        registry.pop(row["id"], None)
    registry.update(receipts)
    live = ASSETS / family.prefix
    live.mkdir(parents=True, exist_ok=True)
    for row in stale:
        if row["path"] not in {r["path"] for r in rows}:
            (ASSETS / row["path"]).unlink(missing_ok=True)
    for row in rows:
        shutil.copyfile(root / "audio" / row["path"], ASSETS / row["path"])
    with TemporaryDirectory(prefix=f".{family.name}-install-", dir=REGISTRY.parent) as temporary:
        next_manifest, next_registry = Path(temporary) / "manifest.json", Path(temporary) / "registry.json"
        catalogue.write(next_manifest, manifest)
        catalogue.write(next_registry, registry)
        shutil.move(next_manifest, ASSETS / "manifest.json")
        shutil.move(next_registry, REGISTRY)
    sources = catalogue.read(SOURCES)
    problems = catalog.problems(catalog.load_manifest(), catalog.load_registry(), sources)
    if problems:
        raise ValueError("installed bank is inconsistent: " + "; ".join(problems[:5]))
    return len(rows), preserved
