"""Build a local Origins preview overlay while keeping the original glTF rig and clips."""

import argparse
from copy import deepcopy
import hashlib
import json
from pathlib import Path
import shutil
import struct

import numpy as np


def read_glb(path):
    original = path.read_bytes()
    magic, version, length, text_length, type_ = struct.unpack_from("<4sIIII", original)
    if (magic, version, length, type_) != (b"glTF", 2, len(original), 0x4E4F534A):
        raise ValueError(f"Expected one JSON and one binary GLB chunk in {path}")
    document = json.loads(original[20:20 + text_length])
    binary_length, type_ = struct.unpack_from("<II", original, 20 + text_length)
    binary = original[28 + text_length:]
    if type_ != 0x004E4942 or len(binary) != binary_length:
        raise ValueError(f"Invalid binary GLB chunk in {path}")
    return document, bytearray(binary)


def digest(path):
    with path.open("rb") as file:
        return hashlib.file_digest(file, "sha256").hexdigest()


def write_preview(original, arrays, destination):
    source, chunk = read_glb(original)
    original_nodes = deepcopy(source["nodes"])
    original_skin = deepcopy(source["skins"])
    original_animations = deepcopy(source["animations"])

    def add(name, kind, width, target, normalized=False):
        data = arrays[name]
        byte_length = data.nbytes
        begin = len(chunk)
        chunk.extend(data.tobytes(order="C"))
        chunk.extend(bytes((-len(chunk)) % 4))
        view = len(source["bufferViews"])
        source["bufferViews"].append({"buffer": 0, "byteOffset": begin, "byteLength": byte_length, "target": target})
        index = len(source["accessors"])
        accessor = {"bufferView": view, "componentType": kind, "count": data.size // (1 if width == "SCALAR" else int(width[-1])), "type": width}
        if normalized:
            accessor["normalized"] = True
        if name == "positions":
            accessor["min"] = data.min(axis=0).tolist()
            accessor["max"] = data.max(axis=0).tolist()
        source["accessors"].append(accessor)
        return index

    positions = arrays["positions"]
    faces = arrays["faces"]
    twice_area = np.linalg.norm(np.cross(positions[faces[:, 1]] - positions[faces[:, 0]],
                                         positions[faces[:, 2]] - positions[faces[:, 0]]), axis=1)
    arrays["faces"] = faces[twice_area > 1e-9]
    if not np.isfinite(positions).all() or not np.allclose(arrays["weights"].sum(axis=1), 1.0):
        raise ValueError("Invalid fitted positions or normalized weights")

    source["meshes"] = [{"name": "BodyParts3D anatomy preview", "primitives": [{
        "attributes": {
            "POSITION": add("positions", 5126, "VEC3", 34962),
            "NORMAL": add("normals", 5126, "VEC3", 34962),
            "JOINTS_0": add("joints", 5121, "VEC4", 34962),
            "WEIGHTS_0": add("weights", 5126, "VEC4", 34962),
            "COLOR_0": add("colors", 5121, "VEC4", 34962, normalized=True),
        },
        "indices": add("faces", 5125, "SCALAR", 34963),
        "material": 0,
    }]}]
    source["materials"] = [{"name": "Anatomy preview skin, eyes and fabric",
                            "pbrMetallicRoughness": {"metallicFactor": 0, "roughnessFactor": 0.7}}]
    for key in ("textures", "images", "samplers"):
        source.pop(key, None)
    source["buffers"][0]["byteLength"] = len(chunk)
    assert source["nodes"] == original_nodes and source["skins"] == original_skin
    assert source["animations"] == original_animations
    text = json.dumps(source, separators=(",", ":")).encode()
    text += b" " * ((-len(text)) % 4)
    total = 12 + 8 + len(text) + 8 + len(chunk)
    destination.write_bytes(struct.pack("<4sIIII", b"glTF", 2, total, len(text), 0x4E4F534A)
                            + text + struct.pack("<II", len(chunk), 0x004E4942) + chunk)
    return len(arrays["faces"])


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("installed", type=Path)
    parser.add_argument("meshes", type=Path)
    parser.add_argument("stage", type=Path)
    parser.add_argument("provenance", type=Path)
    args = parser.parse_args()

    stage = args.stage.resolve()
    if stage == args.installed.resolve() or stage.exists():
        parser.error("Start with a new preview directory.")
    shutil.copytree(args.installed / "assets", stage / "assets")
    shutil.copytree(args.installed / "bin", stage / "bin")
    for name in ("RELEASE", "VERSION"):
        shutil.copy2(args.installed / name, stage / name)
    root = stage / "assets"
    registry_path = root / "registry.json"
    registry = json.loads(registry_path.read_text())
    base = registry["assets"]["human_base"]
    base["license"] = "CC-BY-4.0 + LicenseRef-TBG-Visible-Attribution-1.0"
    base["visual_review"] = "pending"
    provenance = json.loads(args.provenance.read_text())
    provenance["runtime"] = {
        "base_revision": (stage / "VERSION").read_text().strip(),
        "modified": "Replacement exterior fitted to the published bind pose. Joint matrices, actions and sockets remain from Origins.",
        "attribution": "BodyParts3D, © The Database Center for Life Science licensed under CC Attribution 4.0 International.",
    }
    prov_file = root / base["provenance"]["path"]
    prov_file.write_text(json.dumps(provenance, indent=2) + "\n")
    base["provenance"]["sha256"] = digest(prov_file)
    for key, lod in base["lods"].items():
        with np.load(args.meshes / f"{key}.npz") as data:
            dest = root / lod["path"]
            lod["triangles"] = write_preview(args.installed / "assets" / lod["path"], dict(data), dest)
        lod["bytes"] = dest.stat().st_size
        lod["sha256"] = digest(dest)
        print(f"{key}: {lod['triangles']} triangles, {lod['bytes']} bytes")
    registry_path.write_text(json.dumps(registry, indent=2) + "\n")


if __name__ == "__main__":
    main()
