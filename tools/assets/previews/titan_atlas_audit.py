"""Measure the bake method's normal and AO floors inside the published titan UV islands."""

import argparse
from io import BytesIO
import json
from pathlib import Path
import sys

import numpy as np
from PIL import Image, ImageDraw, ImageFilter

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from validators.glb import Glb  # noqa: E402


TITANS = ("tyrannosaurus_mount", "brontosaurus_mount", "ancestral_brontosaurus", "tyrannosaurus_rex")


def texture(glb, texture_index):
    image_index = glb.doc["textures"][texture_index]["source"]
    view_index = glb.doc["images"][image_index]["bufferView"]
    view = glb.doc["bufferViews"][view_index]
    start = view.get("byteOffset", 0)
    with Image.open(BytesIO(glb.bin[start:start + view["byteLength"]])) as image:
        return image.convert("RGB")


def material_triangles(glb, material):
    triangles = []
    for mesh in glb.doc["meshes"]:
        for primitive in mesh["primitives"]:
            if primitive["material"] != material:
                continue
            coords = glb.accessor(primitive["attributes"]["TEXCOORD_0"])
            indices = glb.accessor(primitive["indices"])
            triangles.extend(tuple(coords[i] for i in indices[j:j + 3]) for j in range(0, len(indices), 3))
    return triangles


def texture_floors(image, triangles, channel, threshold):
    mask = Image.new("L", image.size)
    draw = ImageDraw.Draw(mask)
    for triangle in triangles:
        draw.polygon([(u * image.width, v * image.height) for u, v in triangle], fill=255)
    # Exclude the outer pixel of each UV island to avoid raster-coverage rounding at the edge.
    interior = np.asarray(mask.filter(ImageFilter.MinFilter(3))) == 255
    values = np.asarray(image)[:, :, channel][interior]
    return {
        "edge_px": image.width,
        "interior_px": int(values.size),
        "below_threshold": int((values < threshold).sum()),
        "minimum": int(values.min()) if values.size else None,
    }


def audit(path):
    glb = Glb(path.read_bytes())
    output = {}
    for index, material in enumerate(glb.doc["materials"]):
        triangles = material_triangles(glb, index)
        checks = {}
        for key, channel, threshold in (("normalTexture", 2, 135), ("occlusionTexture", 0, 55)):
            image = texture(glb, material[key]["index"])
            checks[key] = texture_floors(image, triangles, channel, threshold)
        output[material["name"]] = checks
    return output


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("asset_root", type=Path)
    parser.add_argument("report", type=Path)
    args = parser.parse_args()
    result = {
        name: audit(args.asset_root / "creatures" / name / "lod0.glb")
        for name in TITANS
    }
    args.report.write_text(json.dumps(result, indent=2) + "\n")
    return int(any(check["below_threshold"] or not check["interior_px"]
                   for asset in result.values() for material in asset.values()
                   for check in material.values()))


if __name__ == "__main__":
    sys.exit(main())
