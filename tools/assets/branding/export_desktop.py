"""Export the owner-supplied application and currency artwork for Origins."""

from pathlib import Path

from PIL import Image

ROOT = Path(__file__).resolve().parents[3]
SOURCE = ROOT / "asset_source/branding"
WINDOWS_SIZES = (16, 24, 32, 48, 64, 128, 256)


def export():
    with Image.open(SOURCE / "desktop-icon.png") as image:
        app = image.convert("RGBA")
    frames = [app.resize((size, size), Image.Resampling.LANCZOS) for size in WINDOWS_SIZES]
    largest = frames[-1]
    largest.save(ROOT / "packaging/linux/tbg-origins.png", optimize=True)
    largest.save(
        ROOT / "packaging/windows/tbg-origins.ico",
        sizes=[frame.size for frame in frames],
        append_images=frames[:-1],
    )

    with Image.open(SOURCE / "tupi-coin.png") as image:
        coin = image.convert("RGBA").resize((128, 128), Image.Resampling.LANCZOS)
    coin.save(ROOT / "assets/ui/icons/tupi_coin.png", optimize=True)


if __name__ == "__main__":
    export()
