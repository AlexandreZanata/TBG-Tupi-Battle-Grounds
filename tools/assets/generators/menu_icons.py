"""Draw the original brass navigation pictograms used by desktop and browser menus."""

from math import cos, pi, sin
from pathlib import Path

from PIL import Image, ImageDraw

OUTPUT = Path(__file__).resolve().parents[3] / "assets/ui/main_menu/icons"
SCALE = 10
BRASS = "#dec793"


def draw_icon(name):
    tile = Image.new("RGBA", (24 * SCALE, 24 * SCALE))
    pen = ImageDraw.Draw(tile)

    def line(points, width=1.65):
        points = [(round(x * SCALE), round(y * SCALE)) for x, y in points]
        pen.line(points, fill=BRASS, width=round(width * SCALE), joint="curve")

    def ring(cx, cy, radius, width=1.6):
        bounds = tuple(round(v * SCALE) for v in (cx-radius, cy-radius, cx+radius, cy+radius))
        pen.ellipse(bounds, outline=BRASS, width=round(width * SCALE))

    if name == "play":
        points = [(7, 3), (21, 12), (7, 21), (7, 3)]
        line(points)
        line([(2.6, 5), (2.6, 19)], 1.25)
    elif name == "account":
        ring(12, 7, 4.3)
        line([(3, 21), (4, 17), (7, 14), (10, 13.4), (14, 13.4), (17, 14), (20, 17), (21, 21), (3, 21)])
    elif name == "settings":
        rim = []
        for tooth in range(8):
            for offset, radius in [(-0.5, 7), (-0.27, 7.4), (-0.2, 9.7), (0.2, 9.7), (0.27, 7.4)]:
                angle = (tooth + offset) * pi / 4
                rim.append((12 + radius * cos(angle), 12 + radius * sin(angle)))
        line(rim + [rim[0]])
        ring(12, 12, 3.25)
    elif name == "updates":
        line([(3, 13), (3, 9), (5, 5.8), (8, 3.8), (12, 3.2), (16, 4.2), (20, 8)])
        line([(20, 2.5), (20, 8.3), (14.2, 8.3)])
        line([(21, 11), (21, 15), (19, 18.2), (16, 20.2), (12, 20.8), (8, 19.8), (4, 16)])
        line([(4, 21.5), (4, 15.7), (9.8, 15.7)])
    elif name == "quit":
        line([(12.5, 3), (4, 3), (4, 21), (12.5, 21)])
        line([(9, 12), (21, 12), (16, 7)])
        line([(21, 12), (16, 17)])

    tile.resize((64, 64), Image.Resampling.LANCZOS).save(OUTPUT / f"{name}.png", optimize=True)


if __name__ == "__main__":
    OUTPUT.mkdir(exist_ok=True, parents=True)
    for icon in ("play", "account", "settings", "updates", "quit"):
        draw_icon(icon)
