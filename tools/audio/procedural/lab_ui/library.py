"""Persist human reviews and assemble verified, approved audition exports."""

from datetime import datetime, timezone
from hashlib import sha256
from io import BytesIO
import json
from pathlib import Path
import re
import subprocess
import tempfile
from zipfile import ZIP_DEFLATED, ZipFile

from .. import store


CRITERIA = (
    "Naturalness",
    "Species identity",
    "Impact",
    "Immersion",
    "Organic texture",
    "Behavior fit",
    "Technical quality",
    "Variation",
    "Origins fit",
)
MAX_ARTIFACT = 32 * 1024 * 1024
MAX_EXPORT = 128 * 1024 * 1024
PATH_PART = re.compile(r"[a-zA-Z0-9_.-]+")
REVIEW_STATES = ("pending", "approved", "rejected")


def checked_path(root, logical, extension):
    parts = logical.split("/") if isinstance(logical, str) else []
    if not parts or any(not PATH_PART.fullmatch(p) or p in (".", "..") for p in parts):
        raise ValueError("Invalid audio path")
    path = root.joinpath(*parts).resolve()
    if not path.is_relative_to(root) or path.suffix != extension:
        raise ValueError("Invalid audio path")
    return path


def _reviewable_artifacts(workspace, record):
    if any(not 0 < record["files"][kind]["bytes"] <= MAX_ARTIFACT for kind in ("wav", "ogg")):
        raise ValueError("Candidate files are too large for the Lab or empty")
    return store.artifacts(workspace, record)


def _read_artifact(path, entry):
    raw = path.read_bytes()
    if sha256(raw).hexdigest() != entry["sha256"]:
        raise ValueError("Candidate artifact changed during the read")
    return raw


def artifact(workspace, record, kind):
    paths = _reviewable_artifacts(workspace, record)
    return _read_artifact(paths[kind], record["files"][kind])


def baseline(assets, record):
    logical = record.get("baseline_path")
    if not logical:
        raise FileNotFoundError("This candidate has no baseline")
    path = checked_path(assets, logical, ".ogg")
    if path.is_file():
        if path.stat().st_size > MAX_ARTIFACT:
            raise ValueError("Baseline is too large for the Lab")
        return path.read_bytes()
    # Sparse checkouts retain the published baseline as a tracked Git blob.
    try:
        result = subprocess.run(
            ["git", "cat-file", "blob", f"HEAD:assets/audio/{logical}"],
            cwd=assets.parent.parent,
            capture_output=True,
            check=True,
            timeout=5,
        )
    except (OSError, subprocess.SubprocessError) as exc:
        raise FileNotFoundError("Baseline audio is unavailable") from exc
    if len(result.stdout) > MAX_ARTIFACT:
        raise ValueError("Baseline is too large for the Lab")
    return result.stdout


def _fingerprint(record):
    return {kind: record["files"][kind]["sha256"] for kind in ("ogg", "wav")}


def load_reviews(workspace):
    file = workspace / "lab-reviews.json"
    if file.exists():
        return json.loads(file.read_text(encoding="utf-8"))
    return {}


def review_for(record, reviews):
    review = reviews.get(record["id"])
    if review and review.get("files") == _fingerprint(record):
        return review
    return {"status": "pending", "favorite": False, "notes": "", "ratings": {}}


def _save_bytes(path, data):
    with tempfile.NamedTemporaryFile(dir=path.parent, delete=False) as output:
        temporary = Path(output.name)
        try:
            output.write(data)
        except OSError:
            output.close()
            temporary.unlink(missing_ok=True)
            raise
    try:
        temporary.replace(path)
    finally:
        temporary.unlink(missing_ok=True)


def save_review(workspace, record, submitted):
    status = submitted.get("status")
    favorite = submitted.get("favorite")
    notes = submitted.get("notes")
    ratings = submitted.get("ratings")
    if status not in REVIEW_STATES or type(favorite) is not bool:
        raise ValueError("Invalid review status")
    if not isinstance(notes, str) or len(notes) > 4000:
        raise ValueError("Notes must be 4,000 characters or fewer")
    if not isinstance(ratings, dict) or any(
        key not in CRITERIA or type(value) is not int or not 1 <= value <= 5
        for key, value in ratings.items()
    ):
        raise ValueError("Ratings must use the listed criteria and a score from 1 to 5")
    _reviewable_artifacts(workspace, record)
    review = {
        "status": status,
        "favorite": favorite,
        "notes": notes,
        "ratings": ratings,
        "files": _fingerprint(record),
        "reviewed_at": datetime.now(timezone.utc).isoformat(),
    }
    reviews = load_reviews(workspace)
    reviews[record["id"]] = review
    content = json.dumps(reviews, ensure_ascii=False, indent=2) + "\n"
    _save_bytes(workspace / "lab-reviews.json", content.encode())
    return review


def approved_archive(workspace, records):
    reviews = load_reviews(workspace)
    approved = [(record, review_for(record, reviews)) for record in records]
    approved = [(record, review) for record, review in approved if review["status"] == "approved"]
    if not approved:
        raise ValueError("Approve a candidate before exporting")
    if sum(record["files"][kind]["bytes"] for record, _ in approved for kind in ("wav", "ogg")) > MAX_EXPORT:
        raise ValueError("Approved files exceed the 128 MiB export limit")
    result = BytesIO()
    contents = []
    with ZipFile(result, "w", compression=ZIP_DEFLATED) as archive:
        for index, (record, review) in enumerate(approved, start=1):
            paths = _reviewable_artifacts(workspace, record)
            files = {}
            for kind in ("ogg", "wav"):
                raw = _read_artifact(paths[kind], record["files"][kind])
                path = f"audio/{index:04d}.{kind}"
                archive.writestr(path, raw)
                files[kind] = record["files"][kind] | {"path": path}
            contents.append(record | {"files": files, "review": review})
        archive.writestr("manifest.json", json.dumps({"assets": contents}, ensure_ascii=False, indent=2) + "\n")
    raw = result.getvalue()
    _save_bytes(workspace / "approved.zip", raw)
    return raw
