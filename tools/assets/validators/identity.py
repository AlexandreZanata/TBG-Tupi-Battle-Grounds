"""ART-016 checks of the published identity family: sidecar layout, target bounds, bones and anchors.

Plain Python (numpy only), so the factory runs them at publish and at validate without Blender.
"""

from pathlib import Path

import numpy as np

from generators import humanoid_family, identity_family
from generators.identity import glb_arrays, sidecar

# ART-016-I03.
MAX_DISPLACEMENT_M = 0.12
MIN_BONE_M = 0.005


def _finding(code, message, hint=""):
    return {"code": code, "severity": "error", "message": message, "hint": hint}


def _layers(header, family_dir):
    """Every layer index names a square of `layers.png` (`width x width*N`, 8-bit grey)."""
    data = (family_dir / "layers.png").read_bytes()
    if data[:8] != b"\x89PNG\r\n\x1a\n" or data[12:16] != b"IHDR":
        return [_finding("identity.layers", "layers.png is not a PNG")]
    width, height = int.from_bytes(data[16:20], "big"), int.from_bytes(data[20:24], "big")
    squares = height // width if width else 0
    if not squares or height % width or data[24] != 8 or data[25] != 0:
        return [_finding("identity.layers", f"layers.png is {width}x{height}; ART-016 wants 8-bit grey squares")]
    bad = [item["id"] for item in header["layers"] if not 0 <= item["index"] < squares]
    return [_finding("identity.layers", f"layers {bad[:4]} index past the {squares} squares")] if bad else []


def _targets(header, area, counts):
    out = []
    for record in header["targets"]:
        for block in record["lods"]:
            end = block["offset"] + block["count"] * sidecar.ENTRY.itemsize
            if block["offset"] % 4 or end > len(area):
                out.append(_finding("identity.offset", f"{record['name']} LOD {block['lod']} runs past the data"))
                continue
            entries = np.frombuffer(area, sidecar.ENTRY, block["count"], block["offset"])
            if len(entries) and entries["index"].max() >= counts[block["lod"]]:
                out.append(_finding("identity.index", f"{record['name']} LOD {block['lod']} names a vertex outside the LOD"))
            moved = np.linalg.norm(entries["position"].astype(float), axis=1).max(initial=0.0) * sidecar.POSITION_UNIT_M
            if moved > MAX_DISPLACEMENT_M:
                out.append(_finding("identity.bounds", f"{record['name']} moves a vertex {moved:.3f} m (ART-016-I03)"))
    return out


def _bones(header, area):
    """Every target's joint deltas at weight 1 keep each bone longer than MIN_BONE_M (ART-016-I03)."""
    names = header["joints"]
    block = header["rest_joints"]
    rest = np.frombuffer(area, "<f4", block["count"] * 3, block["offset"]).reshape(-1, 3).astype(float)
    pairs = [(names.index(child), names.index(parent)) for child, parent in humanoid_family.PARENTS.items()
             if parent is not None and child in names and parent in names]
    out = []
    for record in header["targets"]:
        joints = record["joints"]
        if not joints["count"]:
            continue
        delta = np.frombuffer(area, "<f4", joints["count"] * 3, joints["offset"]).reshape(-1, 3)
        moved = rest + delta
        short = [names[c] for c, p in pairs
                 if np.linalg.norm(moved[c] - moved[p]) < MIN_BONE_M and np.linalg.norm(rest[c] - rest[p]) >= MIN_BONE_M]
        if short:
            out.append(_finding("identity.bones", f"{record['name']} collapses bones {short[:4]} (ART-016-I03)"))
    return out


def _modules(header, area, counts, assets):
    out = []
    for module in header["modules"]:
        for block in module["lods"]:
            path = Path(assets) / "equipment" / module["asset"] / f"lod{block['lod']}.glb"
            anchors = np.frombuffer(area, "<u4", block["vertices"], block["anchors"]["offset"])
            if len(anchors) and anchors.max() >= counts[block["lod"]]:
                out.append(_finding("identity.anchors", f"{module['id']} LOD {block['lod']} anchors outside the canonical"))
            if not path.is_file():
                out.append(_finding("identity.module_missing", f"{module['id']} LOD {block['lod']} file is missing",
                                    f"build {module['asset']}, then rebuild identity_human"))
            elif len(glb_arrays.mesh_positions(path)) != block["vertices"]:
                out.append(_finding("identity.anchors", f"{module['id']} LOD {block['lod']} vertex count differs from its file",
                                    f"rebuild identity_human after {module['asset']}"))
    expected = {row[0] for row in identity_family.module_ids()}
    missing = sorted(expected - {module["id"] for module in header["modules"]})
    if missing:
        out.append(_finding("identity.module_missing", f"the sidecar has no anchors for {missing[:4]}",
                            "build every module, then rebuild identity_human"))
    return out


def inspect(family_dir, assets):
    """Findings for the canonical files in `family_dir`, with modules under `assets/equipment/`."""
    family_dir = Path(family_dir)
    try:
        header, area = sidecar.read((family_dir / "identity.bin").read_bytes())
    except (OSError, ValueError) as error:
        return [_finding("identity.sidecar", f"identity.bin cannot be read: {error}")]
    out = []
    counts = {}
    for lod in (0, 1):
        arrays = glb_arrays.body(family_dir / f"lod{lod}.glb")
        counts[lod] = len(arrays["position"])
        if lod == 0 and arrays["layout"] != header["layout"]:
            out.append(_finding("identity.layout", "the sidecar layout hash differs from lod0.glb (ART-016-I01)"))
        if arrays["joint_names"] != header["joints"]:
            out.append(_finding("identity.joints", f"LOD {lod} skin joints differ from the sidecar"))
    if {item["lod"]: item["vertices"] for item in header["lods"]} != counts:
        out.append(_finding("identity.layout", "the sidecar LOD vertex counts differ from the GLBs"))
    return (out + _targets(header, area, counts) + _bones(header, area) + _layers(header, family_dir)
            + _modules(header, area, counts, assets))
