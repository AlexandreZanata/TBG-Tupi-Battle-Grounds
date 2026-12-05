"""Write and read `identity.bin`, the ART-016 shape-target sidecar (no Blender needed).

Layout: `"TBGI"`, u16 version 1, u16 reserved 0, u32 header length, the UTF-8 JSON header zero-padded
to a multiple of 4, then the data blocks. Header offsets count from the first data byte.
"""

import json
import struct

import numpy as np

MAGIC = b"TBGI"
VERSION = 1
POSITION_UNIT_M = 0.00005
NORMAL_UNIT = 1.0 / 32767
# A vertex enters a sparse block when it moves at least half a position unit or turns its normal.
POSITION_EPSILON_M = POSITION_UNIT_M * 0.5
NORMAL_EPSILON = 1e-3
ENTRY = np.dtype([("index", "<u4"), ("position", "<i2", 3), ("normal", "<i2", 3)])


class Blob:
    """Append-only data area with 4-byte aligned blocks."""

    def __init__(self):
        self.parts, self.size = [], 0

    def add(self, data):
        offset = self.size
        self.parts.append(data)
        self.size += len(data)
        return offset

    def bytes(self):
        return b"".join(self.parts)


def sparse_entries(position_deltas, normal_deltas):
    """Quantize per-vertex deltas into ART-016 entries, keeping only vertices that change."""
    moved = (np.linalg.norm(position_deltas, axis=1) >= POSITION_EPSILON_M) | \
            (np.linalg.norm(normal_deltas, axis=1) >= NORMAL_EPSILON)
    index = np.nonzero(moved)[0]
    entries = np.zeros(len(index), dtype=ENTRY)
    entries["index"] = index
    entries["position"] = np.clip(np.rint(position_deltas[index] / POSITION_UNIT_M), -32767, 32767)
    entries["normal"] = np.clip(np.rint(normal_deltas[index] / NORMAL_UNIT), -32767, 32767)
    return entries


def compose(family, layout, reference, joint_names, rest_joints, lod_vertices, targets, layers, modules):
    """Return the sidecar bytes.

    `targets` is a list of (name, joint deltas (J, 3) or None, {lod: (position (N, 3), normal (N, 3))}) in
    mesh space; `layers` (layer id, strip index) pairs; `modules` a list of (module id, asset id,
    {lod: anchors u32 array}).
    """
    blob = Blob()
    header = {
        "family": family,
        "layout": layout,
        "reference": reference,
        "joints": list(joint_names),
        "rest_joints": {"offset": blob.add(np.asarray(rest_joints, "<f4").tobytes()), "count": len(joint_names)},
        "lods": [{"lod": lod, "vertices": int(count)} for lod, count in sorted(lod_vertices.items())],
        "targets": [],
        "layers": [{"id": layer, "index": int(index)} for layer, index in layers],
        "modules": [],
    }
    for name, joints, lods in targets:
        record = {"name": name, "joints": {"offset": blob.size, "count": 0}, "lods": []}
        if joints is not None and np.abs(joints).max() > 0:
            record["joints"] = {"offset": blob.add(np.asarray(joints, "<f4").tobytes()), "count": len(joints)}
        for lod, (positions, normals) in sorted(lods.items()):
            entries = sparse_entries(np.asarray(positions), np.asarray(normals))
            record["lods"].append({"lod": lod, "offset": blob.add(entries.tobytes()), "count": int(len(entries))})
        header["targets"].append(record)
    for module, asset, anchors in modules:
        lods = [{"lod": lod, "vertices": int(len(values)),
                 "anchors": {"offset": blob.add(np.asarray(values, "<u4").tobytes())}}
                for lod, values in sorted(anchors.items())]
        header["modules"].append({"id": module, "asset": asset, "lods": lods})
    text = json.dumps(header, separators=(",", ":"), sort_keys=False).encode("utf-8")
    padding = b"\0" * (-len(text) % 4)
    return MAGIC + struct.pack("<HHI", VERSION, 0, len(text)) + text + padding + blob.bytes()


def read(data):
    """(header, data area) of sidecar bytes; raises ValueError on a malformed file."""
    if len(data) < 12 or data[:4] != MAGIC:
        raise ValueError("identity.bin: wrong magic")
    version, reserved, length = struct.unpack_from("<HHI", data, 4)
    if version != VERSION or reserved != 0:
        raise ValueError(f"identity.bin: unsupported version {version}")
    start = 12 + length + (-length % 4)
    if start > len(data):
        raise ValueError("identity.bin: header runs past the end")
    return json.loads(data[12:12 + length].decode("utf-8")), data[start:]


def target_entries(header, area, name, lod):
    record = next(target for target in header["targets"] if target["name"] == name)
    block = next(item for item in record["lods"] if item["lod"] == lod)
    return np.frombuffer(area, ENTRY, block["count"], block["offset"])


def target_joints(header, area, name):
    record = next(target for target in header["targets"] if target["name"] == name)
    count = record["joints"]["count"]
    if count == 0:
        return np.zeros((len(header["joints"]), 3))
    return np.frombuffer(area, "<f4", count * 3, record["joints"]["offset"]).reshape(-1, 3)
