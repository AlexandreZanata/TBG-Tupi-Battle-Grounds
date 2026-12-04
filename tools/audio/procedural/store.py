"""Atomically persist audition candidates and verify their rendered files."""

import errno
import hashlib
import json
import re
import wave
from datetime import datetime, timezone
from pathlib import Path
from tempfile import TemporaryDirectory

import numpy as np

from factory.paths import ASSETS, RATE
from processing import dsp, encode
from procedural import quality, specs

CANDIDATE_ID = re.compile(r"[a-z0-9_.-]{1,160}")


def workspace(path: Path) -> Path:
    root = path.resolve()
    shipped = ASSETS.parent.resolve()
    if root == shipped or shipped in root.parents:
        raise ValueError("use a pilot workspace outside shipped audio")
    return root


def artifacts(root: Path, record: dict) -> dict[str, Path]:
    candidate = record["id"]
    if not isinstance(candidate, str) or not CANDIDATE_ID.fullmatch(candidate):
        raise ValueError("invalid candidate id")
    if candidate in (".", ".."):
        raise ValueError("candidate id cannot be a relative path")
    if record["source"] != specs.SOURCE or record["external_samples"] != [] or record["ai_models"] != []:
        raise ValueError("candidate must have procedural-only provenance")
    result = {}
    for extension in ("wav", "ogg"):
        entry = record["files"][extension]
        relative = Path("candidates", candidate, f"candidate.{extension}")
        if entry["path"] != relative.as_posix():
            raise ValueError("candidate artifact path does not match its id")
        path = (root / relative).resolve()
        if not path.is_relative_to(root) or path.stat().st_size != entry["bytes"]:
            raise ValueError(f"candidate artifact {relative} escaped or changed size")
        if hashlib.sha256(path.read_bytes()).hexdigest() != entry["sha256"]:
            raise ValueError(f"candidate artifact {relative} differs from its SHA-256")
        result[extension] = path
    return result


def _json(path: Path) -> dict:
    return json.loads(path.read_text(encoding="utf-8"))


def records(root: Path) -> list[dict]:
    return [_json(path) for path in sorted((root / "candidates").glob("*/record.json"))
            if not path.parent.name.startswith(".")]


def _files(staging: Path, destination: Path, root: Path) -> dict:
    return {
        ext: {
            "path": (destination / f"candidate.{ext}").relative_to(root).as_posix(),
            "sha256": hashlib.sha256((staging / f"candidate.{ext}").read_bytes()).hexdigest(),
            "bytes": (staging / f"candidate.{ext}").stat().st_size,
        }
        for ext in ("wav", "ogg")
    }


def _validate_codec(path: Path, reference: np.ndarray, channels: int, loop: bool) -> dict:
    if encode.ogg_format(path) != (specs.CODEC, RATE, channels):
        raise ValueError("Ogg stream format differs from the requested candidate format")
    decoded = quality.checked_array(encode.read_ogg(path, channels), channels)
    lag = len(reference) - len(decoded)
    if abs(lag) > 1024 or (loop and lag != 0):
        raise ValueError("Ogg stream duration differs from its master")
    output = quality.metrics(decoded, loop)
    quality.enforce(output, "decoded Ogg", loop)
    frames = min(len(reference), len(decoded))
    error = np.sqrt(np.mean((reference[:frames] - decoded[:frames])**2))
    snr = dsp.db(np.sqrt(np.mean(reference[:frames]**2)) / max(float(error), dsp.EPS))
    if snr < 16.0:
        raise ValueError(f"Ogg master-to-decode signal ratio too low ({snr:.1f} dB)")
    return {"decode": output, "codec_snr_db": round(snr, 2)}


def build(root: Path, spec: specs.Candidate) -> tuple[dict, bool]:
    root = workspace(root)
    config = specs.configuration(spec)
    digest = specs.fingerprint(config)
    candidate = ".".join(filter(None, (spec.kind, spec.target, spec.behavior, spec.method,
                                       str(spec.seed), digest[:16])))
    parent = root / "candidates"
    destination = parent / candidate
    parent.mkdir(parents=True, exist_ok=True)
    if not destination.resolve().is_relative_to(root):
        raise ValueError("candidate directory escaped its workspace")
    if destination.exists():
        record = _json(destination / "record.json")
        if record["fingerprint"] != digest or record["id"] != candidate:
            raise ValueError(f"{candidate}: cache metadata mismatch")
        artifacts(root, record)
        return record, True

    channels, loop = config["channels"], config["loop"]
    master = quality.master(specs.render(spec), channels, config["category"], loop)
    metrics = quality.metrics(master, loop)
    quality.enforce(metrics, "WAV master", loop)
    with TemporaryDirectory(prefix=".render-", dir=parent) as temp:
        staging = Path(temp) / candidate
        staging.mkdir()
        encode.write_master(staging / "candidate.wav", master)
        encode.write_ogg(staging / "candidate.ogg", master, specs.OGG_QUALITY)
        metrics.update(_validate_codec(staging / "candidate.ogg", master, channels, loop))
        record = {
            **config,
            "id": candidate,
            "fingerprint": digest,
            "duration_seconds": len(master) / RATE,
            "generated_at": datetime.now(timezone.utc).isoformat(timespec="seconds"),
            "approval": "pending",
            "metrics": metrics,
            "files": _files(staging, destination, root),
        }
        (staging / "record.json").write_text(
            json.dumps(record, indent=2, sort_keys=True, allow_nan=False) + "\n",
            encoding="utf-8",
        )
        try:
            staging.rename(destination)
        except OSError as error:
            if error.errno not in (errno.EEXIST, errno.ENOTEMPTY):
                raise
            cached = _json(destination / "record.json")
            artifacts(root, cached)
            return cached, True
    return record, False


def validate(root: Path, items: list[dict]) -> list[str]:
    if not items:
        raise ValueError("no procedural candidates to validate")
    warnings = []
    by_take: dict[tuple, list[str]] = {}
    for record in items:
        paths = artifacts(root, record)
        with wave.open(str(paths["wav"]), "rb") as master:
            header = (master.getframerate(), master.getnchannels(), master.getsampwidth(),
                      master.getnframes())
        metrics = record["metrics"]
        if header != (RATE, record["channels"], 3, metrics["frames"]):
            raise ValueError(f"{record['id']}: WAV dimensions differ from the registry")
        if encode.ogg_format(paths["ogg"]) != (specs.CODEC, RATE, record["channels"]):
            raise ValueError(f"{record['id']}: Ogg dimensions differ from the registry")
        quality.enforce(metrics, record["id"], record["loop"])
        quality.enforce(metrics["decode"], f"{record['id']} encoded", record["loop"])
        key = (record["target"], record["behavior"], record["files"]["wav"]["sha256"])
        by_take.setdefault(key, []).append(record["id"])
    for clones in by_take.values():
        if len(clones) > 1:
            warnings.append("identical PCM variants: " + ", ".join(clones))
    return warnings
