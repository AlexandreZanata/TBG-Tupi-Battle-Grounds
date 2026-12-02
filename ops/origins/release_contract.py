#!/usr/bin/env python3
"""Describe a dedicated Origins build and classify it against the running authority."""
import argparse
import hashlib
import json
import re
import sys
import tomllib
from pathlib import Path

DIGESTS = ("authority", "catalog", "schema", "edge")
CONTRACT = ("wire", "checkpoint", "runtime", "edge_abi", "catalog", "schema")
SERVER_CRATES = ("tbg-world-server", "tbg-world-protocol", "tbg-world-core", "tbg-world-backend")


def digest_entries(entries):
    digest = hashlib.sha256()
    for name, data in sorted(entries):
        digest.update(name.encode("utf-8") + b"\0" + hashlib.sha256(data).digest())
    return digest.hexdigest()


def file_entries(root, paths):
    for p in sorted(set(paths)):
        if p.is_file():
            yield p.relative_to(root).as_posix(), p.read_bytes()


def locked_server_packages(root):
    """Keep graphics-only library upgrades out of a server promotion."""
    packages = tomllib.loads((root / "Cargo.lock").read_text())["package"]
    todo = [next(p for p in packages if p["name"] == "tbg-world-server")]
    picked = {}
    by_name = {}
    for package in packages:
        by_name.setdefault(package["name"], []).append(package)
    while todo:
        pkg = todo.pop()
        identity = (pkg["name"], pkg["version"], pkg.get("source", ""))
        if identity in picked:
            continue
        picked[identity] = pkg
        for dep in pkg.get("dependencies", []):
            fields = dep.split(" ", 2)
            matches = [p for p in by_name[fields[0]]
                       if len(fields) < 2 or p["version"] == fields[1]]
            if len(fields) == 3:
                matches = [p for p in matches if p.get("source") == fields[2].strip("()")]
            if len(matches) != 1:
                raise ValueError(f"ambiguous locked dependency {dep}")
            todo.extend(matches)
    return json.dumps([picked[k] for k in sorted(picked)], sort_keys=True).encode()


def describe(root):
    files = [root / "rust-toolchain.toml"]
    for name in SERVER_CRATES:
        crate = root / "crates" / name
        files += [crate / "Cargo.toml", crate / "build.rs", *(crate / "src").rglob("*")]
    files.extend((root / "content").rglob("*"))
    entries = list(file_entries(root, files))
    workspace = tomllib.loads((root / "Cargo.toml").read_text())
    # Workspace members such as a new desktop tool cannot change this binary by themselves.
    settings = dict(workspace)
    settings["workspace"] = {k:v for k,v in workspace["workspace"].items()
                             if k not in ("members", "exclude", "default-members")}
    entries.extend([("Cargo.lock:server", locked_server_packages(root)),
                    ("Cargo.toml:settings", json.dumps(settings, sort_keys=True).encode())])
    codec = (root / "crates/tbg-world-protocol/src/codec.rs").read_text()
    wire = ".".join(re.search(rf"VERSION_{key}: u8 = ([0-9]+);", codec)[1]
                    for key in ("MAJOR", "MINOR"))
    world = (root / "crates/tbg-world-core/src/world/checkpoint.rs").read_text()
    magic = re.search(r'const MAGIC: &\[u8; 8\] = b"([A-Z0-9]{8})";', world)[1]
    prefix = "crates/tbg-world-server/src/"
    edge_files = [(n, content) for n, content in entries if n.startswith(
        (prefix + "edge/", prefix + "bin/tbg-world-edge", prefix + "edge_wire"))]
    runtime_codec = (root / "crates/tbg-world-server/src/runtime/cutover/store.rs").read_text()
    runtime_magic = re.search(r'const MAGIC: &\[u8; 8\] = b"([A-Z0-9]{8})";', runtime_codec)[1]
    edge_codec = (root / "crates/tbg-world-server/src/edge_wire.rs").read_text()
    edge_abi = int(re.search(r"EDGE_WIRE_VERSION: u16 = (\d+);", edge_codec)[1])
    return dict(format=1, wire=wire, checkpoint=magic, runtime=runtime_magic, edge_abi=edge_abi,
                authority=digest_entries(entries), edge=digest_entries(edge_files),
                catalog=hashlib.sha256((root / "content/catalog.json").read_bytes()).hexdigest(),
                schema=digest_entries(file_entries(root, (root / "migrations").rglob("*.sql"))))


def read(path):
    if path.stat().st_size > 4096:
        raise ValueError("oversized release contract")
    data = json.loads(path.read_text())
    if (not isinstance(data, dict) or data.keys() != set(DIGESTS + CONTRACT + ("format",))
            or type(data["format"]) is not int or data["format"] != 1
            or any(not isinstance(data[k], str) or not re.fullmatch("[0-9a-f]{64}", data[k]) for k in DIGESTS)
            or not re.fullmatch(r"[0-9]+\.[0-9]+", data["wire"])
            or not re.fullmatch("[A-Z0-9]{8}", data["checkpoint"])
            or not re.fullmatch("[A-Z0-9]{8}", data["runtime"])
            or type(data["edge_abi"]) is not int or not 1 <= data["edge_abi"] <= 65535):
        raise ValueError("unsupported release contract")
    return data


def plan(current, candidate):
    if any(current[k] != candidate[k] for k in CONTRACT):
        return "incompatible"
    if current["authority"] == candidate["authority"] and current["edge"] == candidate["edge"]:
        return "client-only"
    return "live-handoff"


def main():
    args = argparse.ArgumentParser(description=__doc__)
    cmds = args.add_subparsers(dest="action", required=True)
    build = cmds.add_parser("build")
    build.add_argument("root", type=Path)
    compare = cmds.add_parser("plan")
    compare.add_argument("current", type=Path)
    compare.add_argument("candidate", type=Path)
    ns = args.parse_args()
    if ns.action == "plan":
        print(plan(read(ns.current), read(ns.candidate)))
    else:
        print(json.dumps(describe(ns.root.resolve()), sort_keys=True, indent=2))


if __name__ == "__main__":
    try:
        main()
    except (ValueError, TypeError, OSError, KeyError, IndexError) as error:
        sys.exit(f"Invalid dedicated release descriptor: {error}")
