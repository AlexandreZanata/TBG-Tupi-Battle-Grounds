"""ART-017 structural checks of the human wear modules (ADR-0048), in plain Python.

`inspect` gives the findings that block a publish: one anchor per vertex per LOD (`fit.bin` against the
GLB), rigid islands with one anchor and one joint, the slot budgets, head pieces on `head` only, and the
dye mask (metallic-roughness R) present exactly when the item is dyeable. The fit metrics (penetration,
coverage, eye clearance) need the canonical's regions and run in Blender: `wear_fit.py`.

python3 tools/assets/validators/wear.py [<item id> ...]     (prints the findings of published modules)
"""

import json
import struct
import sys
import zlib
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from generators.identity import glb_arrays  # noqa: E402
from generators.identity.wear import catalog, fitfile  # noqa: E402

ASSETS = Path(__file__).resolve().parents[3] / "assets"
DYE_MIN_SHARE = 0.01      # a dyeable module tints at least this share of its atlas


def _finding(code, message, hint=""):
    return {"code": code, "severity": "error", "message": message, "hint": hint}


# --- Files ---------------------------------------------------------------------------------------------

def _png(data):
    """(height, width, channels) uint8 pixels of an 8-bit, non-interlaced PNG."""
    width, height, depth, colour, _, _, interlace = struct.unpack(">IIBBBBB", data[16:29])
    if depth != 8 or interlace:
        raise ValueError("only 8-bit non-interlaced PNG textures are read")
    bpp = {0: 1, 2: 3, 4: 2, 6: 4}[colour]
    chunks, offset = [], 8
    while offset < len(data):
        length, kind = struct.unpack(">I4s", data[offset:offset + 8])
        if kind == b"IDAT":
            chunks.append(data[offset + 8:offset + 8 + length])
        offset += 12 + length
    raw = zlib.decompress(b"".join(chunks))
    stride = width * bpp
    out = bytearray(height * stride)
    above = bytearray(stride)
    for y in range(height):
        start = y * (stride + 1)
        row = _unfilter(raw[start], bytearray(raw[start + 1:start + 1 + stride]), above, bpp)
        out[y * stride:(y + 1) * stride] = row
        above = row
    return np.frombuffer(bytes(out), np.uint8).reshape(height, width, bpp)


def _unfilter(kind, line, above, bpp):
    """Undo one PNG row filter (None, Sub, Up, Average, Paeth) in place."""
    if kind == 1:
        for x in range(bpp, len(line)):
            line[x] = (line[x] + line[x - bpp]) & 255
    elif kind == 2:
        for x in range(len(line)):
            line[x] = (line[x] + above[x]) & 255
    elif kind == 3:
        for x in range(len(line)):
            left = line[x - bpp] if x >= bpp else 0
            line[x] = (line[x] + ((left + above[x]) >> 1)) & 255
    elif kind == 4:
        for x in range(len(line)):
            left = line[x - bpp] if x >= bpp else 0
            up = above[x]
            corner = above[x - bpp] if x >= bpp else 0
            p = left + up - corner
            pa, pb, pc = abs(p - left), abs(p - up), abs(p - corner)
            line[x] = (line[x] + (left if pa <= pb and pa <= pc else (up if pb <= pc else corner))) & 255
    return line


def _image_bytes(glb, index):
    image = glb.doc["images"][index]
    view = glb.doc["bufferViews"][image["bufferView"]]
    start = view.get("byteOffset", 0)
    return glb.bin[start:start + view["byteLength"]]


def _mr_pixels(glb):
    material = glb.doc["materials"][0]
    texture = material.get("pbrMetallicRoughness", {}).get("metallicRoughnessTexture")
    if texture is None:
        return None
    return _png(_image_bytes(glb, glb.doc["textures"][texture["index"]]["source"]))


def _skin(glb):
    _, mesh = glb.skinned_mesh()
    attributes = mesh["primitives"][0]["attributes"]
    names, _ = glb.joints()
    return names, glb.accessor(attributes["JOINTS_0"]).astype(int), glb.accessor(attributes["WEIGHTS_0"])


def _triangles(glb):
    _, mesh = glb.skinned_mesh()
    return len(glb.accessor(mesh["primitives"][0]["indices"])) // 3


# --- Structural findings ------------------------------------------------------------------------------

def _islands(item_id, lod, anchors, islands, names, joints, weights):
    out = []
    for island in np.unique(islands[islands >= 0]):
        members = islands == island
        if len(np.unique(anchors[members])) != 1:
            out.append(_finding("wear.island", f"{item_id} LOD {lod} island {island} has several anchors"))
        heavy = weights[members].argmax(axis=1)
        top = joints[members][np.arange(members.sum()), heavy]
        single = np.isclose(weights[members].max(axis=1), 1.0, atol=2e-3)
        if len(np.unique(top)) != 1 or not single.all():
            out.append(_finding("wear.island", f"{item_id} LOD {lod} island {island} is not one joint at weight 1"))
    return out


def _dye(item, glb):
    pixels = _mr_pixels(glb)
    dyed = 0.0 if pixels is None else float((pixels[..., 0] >= 250).mean())
    stray = 0 if pixels is None else int(pixels[..., 0].max())
    if item["wear"]["dyeable"] and dyed < DYE_MIN_SHARE:
        return [_finding("wear.dye", f"{item['id']} is dyeable but tints {dyed:.1%} of its atlas")]
    if not item["wear"]["dyeable"] and stray > 0:
        return [_finding("wear.dye", f"{item['id']} is not dyeable but its MR red channel reaches {stray}")]
    return []


def _head(item, lod, names, joints, weights):
    if item["wear"]["slot"] != "head":
        return []
    used = {names[j] for j, w in zip(joints.ravel(), weights.ravel()) if w > 0}
    if used - set(catalog.HEAD_JOINTS):
        return [_finding("wear.head", f"{item['id']} LOD {lod} rides {sorted(used)} (head pieces use `head` only)")]
    return []


def item_of(recipe):
    """The catalog item a resolved wear recipe builds (by its visual ordinal)."""
    return catalog.item_for_visual(recipe["sections"]["piece"]["visual"])


def inspect(directory, item):
    """Structural findings of one built wear module directory (lod0.glb, lod1.glb, fit.bin)."""
    directory = Path(directory)
    out = []
    try:
        header, lods = fitfile.load(directory / fitfile.NAME)
    except (OSError, ValueError) as error:
        return [_finding("wear.fit", f"{item['id']}: fit.bin cannot be read: {error}")]
    if header["module"] != catalog.MODULE_PREFIX + item["id"]:
        out.append(_finding("wear.fit", f"fit.bin names {header['module']}"))
    budgets = catalog.budget(item)
    for lod in (0, 1):
        path = directory / f"lod{lod}.glb"
        if not path.is_file() or lod not in lods:
            out.append(_finding("wear.fit", f"{item['id']} LOD {lod} is missing"))
            continue
        glb = glb_arrays.Glb.load(path)
        anchors, islands = lods[lod]
        vertices = len(glb_arrays.mesh_positions(path))
        if len(anchors) != vertices:
            out.append(_finding("wear.anchors", f"{item['id']} LOD {lod}: {len(anchors)} anchors for {vertices} vertices"))
            continue
        triangles = _triangles(glb)
        if triangles > budgets[lod]:
            out.append(_finding("wear.budget", f"{item['id']} LOD {lod}: {triangles} triangles (budget {budgets[lod]})"))
        names, joints, weights = _skin(glb)
        out += _islands(item["id"], lod, anchors, islands, names, joints, weights)
        out += _head(item, lod, names, joints, weights)
        if lod == 0:
            out += _dye(item, glb)
    return out


def main():
    items = [catalog.wearables()[item_id] for item_id in sys.argv[1:]] or catalog.modelled()
    failed = False
    for item in items:
        directory = ASSETS / "equipment" / catalog.asset_id(item["id"])
        if not (directory / "lod0.glb").is_file():
            continue
        findings = inspect(directory, item)
        failed |= bool(findings)
        print(json.dumps({"item": item["id"], "findings": [finding["message"] for finding in findings]}), flush=True)
    sys.exit(1 if failed else 0)


if __name__ == "__main__":
    main()
