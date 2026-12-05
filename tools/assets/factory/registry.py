"""Presentation registry schema v1: strict parsing, validation and canonical bytes (ART-011)."""

import hashlib
import json
import re

from .log import EXIT_USAGE, FactoryError, finding
from .paths import ASSETS, CONTENT, LIMITS, REGISTRY, TYPE_DIRECTORIES, is_asset_id, relative_path_problem

SCHEMA_VERSION = 1
MEDIA_TYPE = "model/gltf-binary"
LOD_KEYS = ("lod0", "lod1", "lod2", "lod3")
STATE_KEY = re.compile(r"[a-z][a-z0-9_]{0,31}")
CLIP_NAME = re.compile(r"[A-Z][A-Za-z0-9]{0,31}")
SHA256 = re.compile(r"[0-9a-f]{64}")
BINDABLE_KINDS = ("creature", "mount", "region", "rider")
RIGGED_TYPES = ("character", "creature")
_TOP_KEYS = {"schema_version", "revision", "assets", "retired"}
_ENTRY_REQUIRED = {"type", "placeholder", "visual_review", "license", "provenance", "definitions", "lods"}
_ENTRY_OPTIONAL = {"rig", "animations", "locomotion_mm_per_s", "sockets", "attach"}


def _reject_duplicates(pairs):
    keys = [key for key, _ in pairs]
    if len(keys) != len(set(keys)):
        duplicate = next(key for key in keys if keys.count(key) > 1)
        raise ValueError(f"duplicate key {duplicate!r}")
    return dict(pairs)


def _reject_constant(name):
    raise ValueError(f"non-finite number {name}")


def parse_strict(raw, limit=None):
    """Parse bounded ASCII JSON and reject duplicate keys at every depth."""
    limit = LIMITS["registry_bytes"] if limit is None else limit
    if len(raw) > limit:
        raise FactoryError("json.too_large", f"document exceeds {limit} bytes", exit_code=EXIT_USAGE)
    try:
        return json.loads(raw.decode("ascii"), object_pairs_hook=_reject_duplicates, parse_constant=_reject_constant)
    except (UnicodeDecodeError, ValueError) as error:
        raise FactoryError("json.malformed", str(error), "use strict ASCII JSON with unique keys", EXIT_USAGE) from error


def render_canonical(document):
    """Sorted keys, two-space indent, ASCII and one trailing newline."""
    return (json.dumps(document, indent=2, sort_keys=True, ensure_ascii=True) + "\n").encode("ascii")


def empty():
    return {"schema_version": SCHEMA_VERSION, "revision": 1, "assets": {}, "retired": []}


def file_digest(path):
    with path.open("rb") as source:
        return hashlib.file_digest(source, "sha256").hexdigest()


def _check_file_record(where, record, expected_path, out):
    if not isinstance(record, dict) or set(record) != {"path", "media_type", "bytes", "sha256", "triangles"}:
        out.append(finding("registry.malformed", f"{where} needs path, media_type, bytes, sha256 and triangles"))
        return
    problem = relative_path_problem(record["path"])
    if problem or record["path"] != expected_path:
        out.append(finding("registry.unsafe_path", f"{where}.path must be {expected_path!r}", problem or ""))
    if record["media_type"] != MEDIA_TYPE:
        out.append(finding("registry.malformed", f"{where}.media_type must be {MEDIA_TYPE}"))
    size = record["bytes"]
    if type(size) is not int or not 0 < size <= LIMITS["glb_bytes"]:
        out.append(finding("asset.size_exceeded", f"{where}.bytes must be 1..{LIMITS['glb_bytes']}"))
    if not isinstance(record["sha256"], str) or SHA256.fullmatch(record["sha256"]) is None:
        out.append(finding("registry.malformed", f"{where}.sha256 must be 64 lowercase hex digits"))
    if type(record["triangles"]) is not int or record["triangles"] < 0:
        out.append(finding("registry.malformed", f"{where}.triangles must be a non-negative integer"))


def _check_names(where, mapping, value_ok, out):
    if not isinstance(mapping, dict):
        out.append(finding("registry.malformed", f"{where} must be an object"))
        return
    for key, value in mapping.items():
        if STATE_KEY.fullmatch(key) is None:
            out.append(finding("registry.invalid_id", f"{where} key {key!r} is not lowercase snake_case"))
        if not value_ok(key, value):
            out.append(finding("registry.malformed", f"{where}.{key} has an invalid value {value!r}"))


def _check_entry(asset_id, entry, out):
    where = f"assets.{asset_id}"
    if not isinstance(entry, dict):
        out.append(finding("registry.malformed", f"{where} must be an object"))
        return
    keys = set(entry)
    missing, unknown = _ENTRY_REQUIRED - keys, keys - _ENTRY_REQUIRED - _ENTRY_OPTIONAL
    if missing or unknown:
        out.append(finding("registry.unknown_field", f"{where}: missing {sorted(missing)}, unknown {sorted(unknown)}"))
        return
    kind = entry["type"]
    if kind not in TYPE_DIRECTORIES:
        out.append(finding("registry.malformed", f"{where}.type must be one of {sorted(TYPE_DIRECTORIES)}"))
        return
    base = f"{TYPE_DIRECTORIES[kind]}/{asset_id}"
    rig = entry.get("rig")
    # Stand-in art may be static; final characters and creatures always carry a rig.
    needs_rig = kind in RIGGED_TYPES and entry["placeholder"] is not True
    if (needs_rig and not is_asset_id(rig)) or (rig is not None and not is_asset_id(rig)):
        out.append(finding("registry.malformed", f"{where}.rig must name a skeleton family for {kind} assets"))
    if rig is not None and kind in ("environment", "equipment"):
        out.append(finding("registry.malformed", f"{where}.rig is not allowed for {kind}; use attach.rigs"))
    if type(entry["placeholder"]) is not bool or entry["visual_review"] not in ("pending", "approved"):
        out.append(finding("registry.malformed", f"{where} needs a boolean placeholder and a visual_review state"))
    if not isinstance(entry["license"], str) or not 0 < len(entry["license"]) <= 64:
        out.append(finding("license.missing", f"{where}.license must be an SPDX or LicenseRef identifier"))
    provenance = entry["provenance"]
    if (not isinstance(provenance, dict) or set(provenance) != {"path", "sha256"}
            or provenance["path"] != f"{base}/provenance.json"
            or not isinstance(provenance["sha256"], str) or SHA256.fullmatch(provenance["sha256"]) is None):
        out.append(finding("license.missing", f"{where}.provenance must record {base}/provenance.json and its sha256"))
    lods = entry["lods"]
    present = [key for key in LOD_KEYS if isinstance(lods, dict) and key in lods]
    if not isinstance(lods, dict) or set(lods) - set(LOD_KEYS) or present != list(LOD_KEYS[: len(present)]) or not present:
        out.append(finding("registry.malformed", f"{where}.lods must be contiguous from lod0"))
    else:
        for key in present:
            _check_file_record(f"{where}.lods.{key}", lods[key], f"{base}/{key}.glb", out)
    definitions = entry["definitions"]
    if not isinstance(definitions, list) or any(
        not isinstance(item, dict) or set(item) != {"kind", "id"} or item["kind"] not in BINDABLE_KINDS
        or not isinstance(item["id"], str) for item in definitions
    ):
        out.append(finding("registry.dangling_reference", f"{where}.definitions must list kind and id pairs"))
    animations = entry.get("animations", {})
    _check_names(f"{where}.animations", animations,
                 lambda _, clip: isinstance(clip, str) and CLIP_NAME.fullmatch(clip) is not None, out)
    _check_names(f"{where}.locomotion_mm_per_s", entry.get("locomotion_mm_per_s", {}),
                 lambda state, speed: state in animations and type(speed) is int and 0 < speed <= 20000, out)
    _check_names(f"{where}.sockets", entry.get("sockets", {}),
                 lambda key, node: node == f"socket_{key}", out)
    attach = entry.get("attach")
    if (kind == "equipment") != (attach is not None):
        out.append(finding("registry.malformed", f"{where}.attach is required for equipment and only for equipment"))
    elif attach is not None and not _attach_ok(attach):
        out.append(finding("registry.malformed", f"{where}.attach needs mode, rigs and a socket for socket mode"))


def _attach_ok(attach):
    if not isinstance(attach, dict) or attach.get("mode") not in ("socket", "skinned"):
        return False
    expected = {"mode", "rigs", "socket"} if attach["mode"] == "socket" else {"mode", "rigs"}
    rigs = attach.get("rigs")
    return (set(attach) == expected and isinstance(rigs, list) and bool(rigs) and all(is_asset_id(rig) for rig in rigs)
            and (attach["mode"] == "skinned" or STATE_KEY.fullmatch(str(attach["socket"])) is not None))


def validate(document):
    """Return every structural finding; an empty list means the registry may be published."""
    out = []
    if not isinstance(document, dict) or set(document) != _TOP_KEYS:
        return [finding("registry.unknown_field", f"top-level keys must be exactly {sorted(_TOP_KEYS)}")]
    if document["schema_version"] != SCHEMA_VERSION:
        return [finding("registry.unsupported_version", f"schema_version must be {SCHEMA_VERSION}",
                        "regenerate the registry with this factory version")]
    if type(document["revision"]) is not int or document["revision"] < 1:
        out.append(finding("registry.malformed", "revision must be a positive integer"))
    assets, retired = document["assets"], document["retired"]
    if not isinstance(assets, dict) or len(assets) > LIMITS["registry_assets"]:
        return out + [finding("registry.malformed", f"assets must be an object with at most {LIMITS['registry_assets']} entries")]
    if not isinstance(retired, list) or retired != sorted(set(retired)) or not all(is_asset_id(item) for item in retired):
        out.append(finding("registry.malformed", "retired must be a sorted list of unique asset IDs"))
        retired = []
    bound = {}
    for asset_id, entry in assets.items():
        if not is_asset_id(asset_id):
            out.append(finding("registry.invalid_id", f"asset ID {asset_id!r} must match [a-z][a-z0-9_]{{0,63}}"))
            continue
        if asset_id in retired:
            out.append(finding("registry.retired_id", f"asset ID {asset_id!r} is retired and cannot be reused"))
        _check_entry(asset_id, entry, out)
        for item in entry.get("definitions", []) if isinstance(entry, dict) else []:
            if isinstance(item, dict) and "kind" in item and "id" in item:
                key = (item["kind"], item["id"])
                if key in bound:
                    out.append(finding("registry.dangling_reference",
                                       f"{key[0]} {key[1]!r} is bound by both {bound[key]!r} and {asset_id!r}"))
                bound[key] = asset_id
    return out


def validate_files(document, assets_root=ASSETS):
    """Compare every listed file with its recorded size and SHA-256."""
    out = []
    for asset_id, entry in document["assets"].items():
        records = [entry["provenance"] | {"bytes": None}] + list(entry["lods"].values())
        for record in records:
            path = assets_root / record["path"]
            if not path.is_file() or not path.resolve().is_relative_to(assets_root.resolve()):
                out.append(finding("asset.file_missing", f"{asset_id}: {record['path']} is missing",
                                   f"run: python3 tools/assets/cli.py build {asset_id}"))
                continue
            if record["bytes"] is None and path.stat().st_size > LIMITS["provenance_bytes"]:
                out.append(finding("asset.size_exceeded", f"{asset_id}: {record['path']} exceeds its byte limit"))
            elif record["bytes"] is not None and path.stat().st_size != record["bytes"]:
                out.append(finding("asset.hash_mismatch", f"{asset_id}: {record['path']} size differs from the registry"))
            elif file_digest(path) != record["sha256"]:
                out.append(finding("asset.hash_mismatch", f"{asset_id}: {record['path']} SHA-256 differs from the registry"))
    return out


def public_definitions(content_root=CONTENT):
    """Catalog entries plus the nested public definitions of ADR-0024 and
    ADR-0027: a mount's Evolution forms and its rider, and each region's farm
    species with their elite (mini-boss) forms."""
    catalog = json.loads((content_root / "catalog.json").read_text(encoding="ascii"))
    known = {(item["kind"], item["id"]) for item in catalog["entries"]}
    for item in catalog["entries"]:
        if item["kind"] not in ("mount", "region"):
            continue
        definition = json.loads((content_root / item["path"]).read_text(encoding="utf-8"))
        known.update(("mount", stage["id"]) for stage in definition.get("evolution", []))
        known.update(("mount", stable["id"]) for stable in definition.get("stable_mounts", []))
        # A stable mount may carry its own Evolution forms (the starter herbivores).
        known.update(("mount", stage["id"]) for stable in definition.get("stable_mounts", [])
                     for stage in stable.get("evolution", []))
        # ADR-0027: the character on foot, nested in its mount.
        if "rider" in definition:
            known.add(("rider", definition["rider"]["id"]))
        for species in definition.get("herds", []) + definition.get("species", []):
            known.add(("creature", species["id"]))
            if "elite" in species:
                known.add(("creature", species["elite"]["id"]))
    return known


def validate_bindings(document, content_root=CONTENT):
    """Every bound gameplay definition must exist in the checked catalog (C014-I06)."""
    known = public_definitions(content_root)
    return [
        finding("registry.dangling_reference", f"{asset_id}: {item['kind']} {item['id']!r} is not in content/catalog.json")
        for asset_id, entry in document["assets"].items()
        for item in entry["definitions"] if (item["kind"], item["id"]) not in known
    ]


def load(path=REGISTRY):
    if not path.exists():
        return empty()
    document = parse_strict(path.read_bytes())
    findings = validate(document)
    if findings:
        raise FactoryError(findings[0]["code"], findings[0]["message"], "fix assets/registry.json", EXIT_USAGE)
    return document


def write_atomic(document, path=REGISTRY):
    """Publish canonical bytes through a same-directory rename."""
    path.parent.mkdir(parents=True, exist_ok=True)
    staged = path.with_name(path.name + ".staging")
    staged.write_bytes(render_canonical(document))
    staged.replace(path)
