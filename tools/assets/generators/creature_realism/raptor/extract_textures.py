"""Extract embedded PNG textures from an exported GLB for inspection (CR02 / CR03)."""

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[3]))

from validators.glb import Glb  # noqa: E402


def extract(glb_path, out_dir):
    glb = Glb(Path(glb_path).read_bytes())
    out = Path(out_dir)
    out.mkdir(parents=True, exist_ok=True)
    saved = []
    for idx, img in enumerate(glb.doc.get("images", [])):
        bv = glb.doc["bufferViews"][img["bufferView"]]
        start = bv.get("byteOffset", 0)
        end = start + bv["byteLength"]
        name = img.get("name", f"tex_{idx}").replace("/", "_")
        path = out / f"{idx:02d}_{name}.png"
        path.write_bytes(glb.bin[start:end])
        saved.append(path)
    return saved


if __name__ == "__main__":
    paths = extract(sys.argv[1], sys.argv[2])
    for p in paths:
        print(f"Extracted {p} ({p.stat().st_size:,} bytes)")
