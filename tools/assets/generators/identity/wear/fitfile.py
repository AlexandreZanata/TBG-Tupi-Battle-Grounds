"""Write and read `fit.bin`, the factory-side fit record a wear module publishes beside its LODs (ART-017).

The canonical's rebuild copies the anchors into `identity.bin`; the validators read the rigid islands. The
client never loads this file. Layout (little endian): `"TBGW"`, u16 version 1, u16 reserved 0, u32 header
length, the UTF-8 JSON header zero-padded to a multiple of 4, then the data blocks. Per LOD the header
names a block of `u32` anchors (canonical vertex per exported vertex) and a block of `i32` island ids
(-1 for cloth, otherwise the rigid island). Offsets count from the first data byte.
"""

import json
import struct

import numpy as np

from ..sidecar import Blob

MAGIC = b"TBGW"
VERSION = 1
NAME = "fit.bin"


def compose(module_id, layout, lods, report):
    """Bytes of a fit record. `lods` maps LOD -> (anchors, islands); `report` is the build's fit summary."""
    blob = Blob()
    header = {"module": module_id, "layout": layout, "report": report, "lods": []}
    for lod, (anchors, islands) in sorted(lods.items()):
        anchors = np.asarray(anchors, "<u4")
        islands = np.asarray(islands, "<i4")
        if len(anchors) != len(islands):
            raise ValueError(f"{module_id} LOD {lod}: {len(anchors)} anchors for {len(islands)} islands")
        header["lods"].append({"lod": lod, "vertices": int(len(anchors)),
                               "anchors": {"offset": blob.add(anchors.tobytes())},
                               "islands": {"offset": blob.add(islands.tobytes())}})
    text = json.dumps(header, separators=(",", ":"), sort_keys=True).encode("utf-8")
    padding = b"\0" * (-len(text) % 4)
    return MAGIC + struct.pack("<HHI", VERSION, 0, len(text)) + text + padding + blob.bytes()


def read(data):
    """(header, {lod: (anchors, islands)}) of fit bytes; raises ValueError on a malformed file."""
    if len(data) < 12 or data[:4] != MAGIC:
        raise ValueError("fit.bin: wrong magic")
    version, reserved, length = struct.unpack_from("<HHI", data, 4)
    if version != VERSION or reserved != 0:
        raise ValueError(f"fit.bin: unsupported version {version}")
    start = 12 + length + (-length % 4)
    if start > len(data):
        raise ValueError("fit.bin: header runs past the end")
    header = json.loads(data[12:12 + length].decode("utf-8"))
    area = data[start:]
    lods = {}
    for block in header["lods"]:
        count = block["vertices"]
        for key in ("anchors", "islands"):
            if block[key]["offset"] + 4 * count > len(area):
                raise ValueError(f"fit.bin: LOD {block['lod']} {key} run past the end")
        anchors = np.frombuffer(area, "<u4", count, block["anchors"]["offset"])
        islands = np.frombuffer(area, "<i4", count, block["islands"]["offset"])
        lods[block["lod"]] = (anchors, islands)
    return header, lods


def load(path):
    with open(path, "rb") as source:
        return read(source.read())
