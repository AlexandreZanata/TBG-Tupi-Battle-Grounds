#!/usr/bin/env python3
"""Validate owner-approved NPC voice receipts before admitting audio to the distribution tree."""

import argparse
import json
from pathlib import Path
import shutil
import sys

from content import LOCALES, catalogue, read
from generate import LIMIT, ROOT, digest, file_digest, json_bytes, receipts, write_atomic

MANIFEST = "manifest.json"


def approved_rows(review, approval, authored):
    decision = read(approval)
    if decision.get("version") != 1 or not decision.get("rights_evidence") or decision.get("redistribution_cleared") is not True:
        raise ValueError("an explicit owner redistribution decision is required")
    selected = decision["approved"]
    if not isinstance(selected, dict) or not selected:
        raise ValueError("approval does not name any hashes")
    review_rows = {row["path"]: row for row in receipts(review)}
    result = {}
    for rel, sha256 in selected.items():
        row = review_rows.get(rel)
        current = authored.get((row["npc"], row["cue"])) if row else None
        if not row or row["cue"] == "calibration" or row["file_sha256"] != sha256 or not current:
            raise ValueError(f"approval does not match a distributable candidate: {rel}")
        if row["text_sha256"] != digest(current[row["locale"]].encode()):
            raise ValueError(f"the authored text has changed: {rel}")
        result[rel] = {**row, "status": "owner_approved"}
    if sum((review / rel).stat().st_size for rel in result) > LIMIT:
        raise ValueError("approved files exceed the dialogue budget")
    return result, decision["rights_evidence"]


def check_release(root, authored):
    if not root.exists():
        return 0
    disk = {path.relative_to(root).as_posix() for path in root.rglob("*") if path.is_file()}
    if not disk:
        return 0
    asset_index = read(root / MANIFEST)
    if asset_index["version"] != 1 or not asset_index.get("rights_evidence"):
        raise ValueError("dialogue package lacks its rights evidence")
    total = 0
    expected = {MANIFEST}
    for row in asset_index["entries"]:
        locale, npc, cue = row["locale"], row["npc"], row["cue"]
        if row["status"] != "owner_approved" or locale not in LOCALES or cue == "calibration":
            raise ValueError("unapproved or invalid dialogue entry")
        current = authored.get((npc, cue))
        relative = f"{locale}/{npc}/{cue}.ogg"
        if not current or row["path"] != relative or relative in expected:
            raise ValueError(f"unknown, unsafe or duplicate dialogue cue: {relative}")
        path = root / relative
        if path.resolve() != path or not path.is_file() or file_digest(path) != row["file_sha256"]:
            raise ValueError(f"missing, redirected or changed dialogue: {relative}")
        if digest(current[locale].encode()) != row["text_sha256"]:
            raise ValueError(f"stale dialogue text: {relative}")
        expected.add(relative)
        total += path.stat().st_size
    if disk != expected or total > LIMIT:
        raise ValueError("the release directory contains unlisted files or exceeds its budget")
    return len(expected)-1


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    subcommands = parser.add_subparsers(dest="command", required=True)
    subcommands.add_parser("check-release")
    copy = subcommands.add_parser("publish")
    copy.add_argument("--review", type=Path, required=True)
    copy.add_argument("--approval", type=Path, required=True)
    args = parser.parse_args()
    _, authored = catalogue(ROOT)
    root = ROOT / "assets/audio/dialogue"
    if args.command == "publish":
        rows, rights = approved_rows(args.review.resolve(), args.approval, authored)
        if root.exists() and any(root.iterdir()):
            raise ValueError("publish into a fresh dialogue directory; examine the prior release first")
        for rel in rows:
            output = root / rel
            output.parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(args.review / rel, output)
        write_atomic(root / MANIFEST, json_bytes({"version": 1, "rights_evidence": rights,
                                                "entries": list(rows.values())}))
    print(f"{check_release(root, authored)} approved dialogue clips")


if __name__ == "__main__":
    try:
        main()
    except (OSError, KeyError, TypeError, ValueError, json.JSONDecodeError) as error:
        print(str(error), file=sys.stderr)
        raise SystemExit(1)
