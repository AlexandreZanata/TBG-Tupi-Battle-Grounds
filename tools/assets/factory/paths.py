"""Repository roots, identifier grammar and safe relative paths (ART-011, C014)."""

import json
import re
from pathlib import Path, PurePosixPath

from .log import EXIT_USAGE, FactoryError

TOOLS_ROOT = Path(__file__).resolve().parents[1]
REPO_ROOT = TOOLS_ROOT.parents[1]
ASSET_SOURCE = REPO_ROOT / "asset_source"
ASSETS = REPO_ROOT / "assets"
CONTENT = REPO_ROOT / "content"
WORK = REPO_ROOT / ".local" / "asset-factory"
REGISTRY = ASSETS / "registry.json"

ASSET_ID = re.compile(r"[a-z][a-z0-9_]{0,63}")
_SEGMENT = re.compile(r"[a-z0-9][a-z0-9_.-]*")

CONFIG = json.loads((TOOLS_ROOT / "config" / "factory.json").read_text(encoding="ascii"))
LIMITS = CONFIG["limits"]
TYPE_DIRECTORIES = CONFIG["type_directories"]


def is_asset_id(value):
    return isinstance(value, str) and ASSET_ID.fullmatch(value) is not None


def relative_path_problem(value):
    """Return why `value` is not a safe in-root relative path, or None."""
    if not isinstance(value, str) or not value:
        return "must be a non-empty string"
    if len(value.encode("utf-8")) > LIMITS["path_bytes"]:
        return f"exceeds {LIMITS['path_bytes']} bytes"
    if "\\" in value or ":" in value or value.startswith("/"):
        return "must be relative, with forward slashes and no scheme or drive"
    parts = PurePosixPath(value).parts
    if PurePosixPath(value).as_posix() != value or len(parts) < 2:
        return "must be a normalized path below a type directory"
    if any(_SEGMENT.fullmatch(part) is None or part in (".", "..") for part in parts):
        return "segments use [a-z0-9_.-] and never traverse upward"
    return None


def resolve_inside(root, relative):
    """Resolve a validated relative path and reject symlink escapes."""
    problem = relative_path_problem(relative)
    if problem:
        raise FactoryError("path.unsafe", f"{relative!r} {problem}", exit_code=EXIT_USAGE)
    resolved = (root / relative).resolve()
    if not resolved.is_relative_to(root.resolve()):
        raise FactoryError("path.unsafe", f"{relative!r} resolves outside {root.name}/", exit_code=EXIT_USAGE)
    return resolved
