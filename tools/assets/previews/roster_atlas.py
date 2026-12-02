"""Build reusable roster UI sheets with the same orthographic views on every platform."""

from pathlib import Path
import shutil
import tempfile

from PIL import Image
from factory import blender
from factory.paths import ASSETS, TOOLS_ROOT, WORK


def render(asset_id, high=None):
    destination = ASSETS / "ui" / "roster"
    destination.mkdir(parents=True, exist_ok=True)
    WORK.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=WORK) as directory:
        work = Path(directory)
        source = high or ASSETS / "characters" / asset_id / "lod0.glb"
        blender.run(TOOLS_ROOT / "previews/roster.py", [source, work, asset_id],
                    WORK / f"roster-preview-{asset_id}.log", 900)
        shutil.copyfile(work / f"{asset_id}_portrait.png", destination / f"{asset_id}_portrait.png")
        for pose in ("foot","mounted"):
            sheet = Image.new("RGBA", (8*224,256))
            for angle in range(8):
                with Image.open(work / f"{asset_id}_{pose}_{angle}.png") as image:
                    sheet.paste(image, (angle*224,0))
            sheet.save(destination / f"{asset_id}_{pose}.png", optimize=True)
