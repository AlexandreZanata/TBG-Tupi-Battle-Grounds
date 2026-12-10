"""Paint the baked skin atlas of a canonical titan mount without altering its rig or LODs."""

from io import BytesIO
import json
import struct

from factory import registry
from factory.log import FactoryError
from validators.glb import Glb

LODS = ("lod0.glb", "lod1.glb", "lod2.glb")


def _source_dir(assets, source):
    return assets / "creatures" / source


def _source_key(path, assets):
    return "assets/" + path.relative_to(assets).as_posix()


def source_hashes(assets, source):
    """Include the exact canonical mesh and texture bytes in the coat cache and provenance."""
    root = _source_dir(assets, source)
    try:
        return {
            _source_key(root / name, assets): registry.file_digest(root / name)
            for name in (*LODS, "provenance.json")
        }
    except FileNotFoundError as error:
        raise FactoryError("coat.source_missing", f"missing canonical mount file: {error.filename}",
                           f"build {source} before building its coats") from error


def source_metadata(assets, source):
    path = _source_dir(assets, source) / "provenance.json"
    provenance = json.loads(path.read_text(encoding="ascii"))
    return {key: provenance[key] for key in ("blender_version", "export_settings")}


def _srgb_to_linear(rgb, np):
    return np.where(rgb <= 0.04045, rgb / 12.92, ((rgb + 0.055) / 1.055) ** 2.4)


def _linear_to_srgb(rgb, np):
    return np.where(rgb <= 0.0031308, rgb * 12.92, 1.055 * rgb ** (1 / 2.4) - 0.055)


def _paint(png, appearance):
    import numpy as np
    from PIL import Image

    with Image.open(BytesIO(png)) as image:
        rgba = np.asarray(image.convert("RGBA")).copy()
    rgb = _srgb_to_linear(rgba[:, :, :3].astype(np.float32) / 255, np)
    luma = rgb @ np.array([0.2126, 0.7152, 0.0722], dtype=np.float32)
    palette = np.array([[appearance[f"{tone}_{axis}"] for axis in "rgb"]
                        for tone in ("shadow", "midtone", "light")], dtype=np.float32)
    # Chromatic oral tissue, dark crevices and pale keratin retain their pigment.
    bright = np.clip((luma - 0.39) / 0.23, 0, 1)
    shade = np.clip((0.032 - luma) / 0.022, 0, 1)
    redness = np.clip((rgb[:, :, 0] - rgb[:, :, 1] * 1.43 - 0.014) * 16, 0, 1)
    keep = np.maximum(np.maximum(bright, shade), redness)
    for channel in range(3):
        painted = np.interp(luma, (0.02, 0.24, 0.61), palette[:, channel])
        painted = np.clip(painted * (1 - keep) + rgb[:, :, channel] * keep, 0, 1)
        rgba[:, :, channel] = np.rint(_linear_to_srgb(painted, np) * 255).astype(np.uint8)
    output = BytesIO()
    Image.fromarray(rgba).save(output, format="PNG", compress_level=6)
    return output.getvalue()


def _replace_atlas(data, appearance):
    glb = Glb(data)
    document = glb.doc
    # The canonical body is the single material outside the independent eye primitive.
    skins = [mat for mat in document["materials"] if "_CR_Skin" in mat["name"]]
    if len(skins) != 1:
        raise FactoryError("coat.missing_skin", "canonical mount must have one baked skin material")
    texture = skins[0]["pbrMetallicRoughness"]["baseColorTexture"]["index"]
    image = document["images"][document["textures"][texture]["source"]]
    view = document["bufferViews"][image["bufferView"]]
    start, length = view.get("byteOffset", 0), view["byteLength"]
    if image["mimeType"] != "image/png":
        raise FactoryError("coat.invalid_atlas", "canonical mount skin atlas must be an embedded PNG")
    next_offset = start + length + (-length % 4)
    painted = _paint(glb.bin[start:start + length], appearance)
    padded = painted + b"\x00" * (-len(painted) % 4)
    change = len(padded) - (next_offset - start)
    binary = glb.bin[:start] + padded + glb.bin[next_offset:]
    view["byteLength"] = len(painted)
    for item in document["bufferViews"]:
        offset = item.get("byteOffset", 0)
        if offset >= next_offset:
            item["byteOffset"] = offset + change
    document["buffers"][0]["byteLength"] = len(binary)

    json_chunk = json.dumps(document, separators=(",", ":"), ensure_ascii=True).encode("ascii")
    json_chunk += b" " * (-len(json_chunk) % 4)
    return b"".join((
        struct.pack("<4sII", b"glTF", 2, 28 + len(json_chunk) + len(binary)),
        struct.pack("<I4s", len(json_chunk), b"JSON"), json_chunk,
        struct.pack("<I4s", len(binary), b"BIN\0"), binary,
    ))


def build(recipe, assets, source, source_digests, out_dir):
    """Derive each market asset from the exact published mount and retain its exporter provenance."""
    root = _source_dir(assets, source)
    if source_hashes(assets, source) != source_digests:
        raise FactoryError("coat.source_changed", "canonical mount changed while preparing coat",
                           "retry after the canonical mount build")
    for name in LODS:
        output = _replace_atlas((root / name).read_bytes(), recipe["sections"]["appearance"])
        (out_dir / name).write_bytes(output)
    metadata = source_metadata(assets, source)
    (out_dir / "blender_result.json").write_text(json.dumps(metadata), encoding="ascii")
