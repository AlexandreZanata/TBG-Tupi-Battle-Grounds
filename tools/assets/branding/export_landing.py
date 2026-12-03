"""Export the Origins landing-page logo and browser icons from approved masters."""

from pathlib import Path

from PIL import Image

ROOT = Path(__file__).resolve().parents[3]
SOURCE = ROOT / "asset_source/branding"
LANDING = ROOT / "web/landing"


def export():
    with Image.open(SOURCE / "landing-logo-wide.webp") as logo:
        for width in (192, 384, 768):
            height = width * logo.height // logo.width
            logo.resize((width, height), Image.Resampling.LANCZOS).save(
                LANDING / f"media/origins-logo-{width}.webp", quality=88, method=6
            )

    with Image.open(SOURCE / "desktop-icon.png") as icon:
        frames = [icon.resize((size, size), Image.Resampling.LANCZOS) for size in (16, 32, 48)]
        icon.resize((180, 180), Image.Resampling.LANCZOS).save(
            LANDING / "apple-touch-icon.png", optimize=True
        )
    frames[1].save(LANDING / "media/icon-32.png", optimize=True)
    frames[-1].save(
        LANDING / "favicon.ico",
        sizes=[frame.size for frame in frames],
        append_images=frames[:-1],
    )


if __name__ == "__main__":
    export()
