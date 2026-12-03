"""Build the TBG Origins identity exports from the hand-lettered vector master."""
import json
import os
import shutil
import subprocess
import tempfile
from hashlib import sha256
from pathlib import Path
from xml.etree import ElementTree as ET

from PIL import Image

ROOT = Path(__file__).resolve().parents[3]
SOURCE = ROOT / "asset_source/branding"
PUBLISHED = ROOT / "assets/branding"
EXPORTS = SOURCE / "exports"
ICONS = EXPORTS / "icons"
LANDING = ROOT / "web/landing"
MASTER = SOURCE / "frontier-seal.svg"
SVG = "http://www.w3.org/2000/svg"
XLINK = "http://www.w3.org/1999/xlink"
ET.register_namespace("", SVG)
ET.register_namespace("xlink", XLINK)


def variant(temp, name, layer, box, fill=None):
    tree = ET.parse(MASTER)
    root = tree.getroot()
    root.set("viewBox", f"0 0 {box[0]} {box[1]}")
    root.set("width", str(box[0]))
    root.set("height", str(box[1]))
    artwork = root.find(f"{{{SVG}}}use")
    artwork.set(f"{{{XLINK}}}href", "#" + layer)
    if fill:
        artwork.set("fill", fill)
    path = temp / f"{name}.svg"
    tree.write(path, encoding="utf-8", xml_declaration=True)
    return path


def render(source, dest, width, env):
    subprocess.run(
        ["inkscape", str(source), f"--export-filename={dest}", f"--export-width={width}"],
        env=env, check=True,
    )
    # Drop editor metadata, including machine profile information.
    with Image.open(dest) as image:
        pixels = image.convert("RGBA")
    pixels.save(dest, optimize=True)


def webp(png, dest, width, height):
    with Image.open(png) as image:
        fitted = image.convert("RGBA")
        fitted.thumbnail((width, height), Image.Resampling.LANCZOS)
    canvas = Image.new("RGBA", (width, height))
    canvas.alpha_composite(fitted, ((width - fitted.width) // 2, (height - fitted.height) // 2))
    canvas.save(dest, "WEBP", lossless=True, method=6)


def export_icons(temp, env):
    icon = variant(temp, "app_icon", "app-art", (192, 192))
    small = variant(temp, "app_icon_small", "small-app-art", (96, 96))
    frames = []
    for size in (16, 24, 32, 48, 64, 128, 180, 256, 512):
        path = ICONS / f"icon_{size}.png"
        render(small if size <= 32 else icon, path, size, env)
        if size <= 256 and size != 180:
            with Image.open(path) as image:
                frames.append(image.copy())
    frames[-1].save(ROOT / "packaging/windows/tbg-origins.ico", format="ICO",
                    sizes=[image.size for image in frames], append_images=frames[:-1])
    frames[2].save(LANDING / "favicon.ico", format="ICO", sizes=[f.size for f in frames[:3]],
                   append_images=frames[:2])
    for size, dest in (
        (32, PUBLISHED / "icon_32.png"), (32, LANDING / "media/icon-32.png"),
        (180, LANDING / "apple-touch-icon.png"), (256, ROOT / "packaging/linux/tbg-origins.png"),
    ):
        shutil.copyfile(ICONS / f"icon_{size}.png", dest)
    webp(ICONS / "icon_256.png", LANDING / "media/emblem-256.webp", 256, 256)
    webp(ICONS / "icon_256.png", LANDING / "media/emblem-160.webp", 160, 160)


def export():
    ICONS.mkdir(parents=True, exist_ok=True)
    PUBLISHED.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory() as work:
        temp = Path(work)
        env = {**os.environ, "INKSCAPE_PROFILE_DIR": str(temp / "profile")}
        render(MASTER, EXPORTS / "logo_main.png", 2880, env)
        render(MASTER, PUBLISHED / "logo_menu.png", 896, env)
        for name, layer, box, width, fill in (
            ("horizontal", "horizontal-art", (840, 215), 1440, None),
            ("simplified", "flat-title", (630, 216), 960, "#a07c47"),
            ("monochrome", "one-ink-art", (650, 310), 960, "#202c26"),
            ("dark_surface", "dark-surface-art", (630, 342), 960, None),
            ("light_surface", "light-surface-art", (630, 342), 960, None),
            ("symbol", "seal", (142, 116), 640, None),
        ):
            path = variant(temp, name, layer, box, fill)
            dest = EXPORTS / f"logo_{name}.png"
            render(path, dest, width, env)
            if name == "symbol":
                # Keep a compact standalone SVG with just the symbol and its dependencies.
                tree = ET.parse(path)
                defs = tree.getroot().find(f"{{{SVG}}}defs")
                for element in list(defs):
                    if element.get("id") not in {"seal", "dial", "skull", "bone", "enamel"}:
                        defs.remove(element)
                tree.write(EXPORTS / "logo_symbol.svg", encoding="utf-8", xml_declaration=True)
            if name == "horizontal":
                webp(dest, LANDING / "media/wordmark-320.webp", 320, 88)
        export_icons(temp, env)
    record = {
        "schema_version": 1,
        "asset_id": "frontier_seal",
        "author": "TBG Asset Factory (original project work)",
        "license": "LicenseRef-TBG-Visible-Attribution-1.0",
        "source": str(MASTER.relative_to(ROOT)),
        "source_sha256": sha256(MASTER.read_bytes()).hexdigest(),
        "generator": str(Path(__file__).resolve().relative_to(ROOT)),
        "generator_sources_sha256": sha256(Path(__file__).read_bytes()).hexdigest(),
        "third_party_inputs": [],
    }
    (PUBLISHED / "provenance.json").write_text(json.dumps(record, indent=2) + "\n")


if __name__ == "__main__":
    export()
