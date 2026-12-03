"""Paint the frontier cartographer's pins and one guttered GPU atlas."""
import json
import math
from pathlib import Path

from PIL import Image, ImageDraw

from city_map_glyphs import SERVICES, paint

OUT = Path(__file__).resolve().parents[3] / "assets/ui/map_icons"
TILE = 64
SS = 4
INK = "#211e19"
CREAM = "#fff0c3"
BRASS = "#c49f61"
MOSS = "#94b889"
AQUA = "#92d5ca"
RUST = "#e6a172"
STONE = "#c6bc9d"


def icon(name):
    image = Image.new("RGBA", (TILE * SS, TILE * SS))
    d = ImageDraw.Draw(image)
    pts = lambda points: [(round(x * SS), round(y * SS)) for x, y in points]

    def poly(points, color):
        d.polygon(pts(points), fill=color, outline=INK, width=SS)

    def line(points, color=CREAM, width=2.2):
        d.line(pts(points), fill=color, width=round(width * SS), joint="curve")

    def oval(box, color):
        d.ellipse(tuple(round(v * SS) for v in box), fill=color, outline=INK, width=SS)

    if name == "player":
        poly([(32, 3), (54, 54), (32, 44), (10, 54)], "#fff2be")
        poly([(32, 8), (32, 41), (14, 50)], "#e1ae5f")
        return image.resize((TILE, TILE), Image.Resampling.LANCZOS)
    edges = [(32, 3), (54, 14), (60, 36), (49, 53), (32, 61), (15, 53), (4, 36), (10, 14)]
    poly(edges, "#403322")
    poly([(32 + (x-32)*.92, 32+(y-32)*.92) for x, y in edges], "#c29e63")
    edge = "#b45745" if name == "peer-pvp" else "#7fc4c9" if name == "peer" else "#5a5442"
    poly([(32+(x-32)*.79, 32+(y-32)*.79) for x, y in edges], edge)
    poly([(32+(x-32)*.70, 32+(y-32)*.70) for x, y in edges], "#3d4036")
    line([(11, 28), (16, 17), (30, 10)], "#f1d196", 1)
    if name in SERVICES:
        paint(name, poly, line, oval)
    elif name in ("lodge", "stable"):
        poly([(15,31),(32,16),(49,30),(46,33),(32,23),(18,34)], BRASS)
        poly([(20,32),(32,23),(44,32),(44,44),(20,44)], "#bb9c6b")
        if name == "stable":
            poly([(24,28),(39,28),(40,38),(36,43),(29,43),(24,38)], STONE)
            poly([(29,28),(35,28),(36,35),(34,38),(31,38),(29,35)], "#494535")
        else:
            poly([(28,32),(35,32),(35,44),(28,44)], INK)
    elif name == "passage":
        poly([(16,46),(16,21),(24,16),(24,43)], STONE)
        poly([(40,43),(40,16),(48,21),(48,46)], STONE)
        poly([(19,19),(24,14),(41,14),(46,20),(40,23),(25,23)], BRASS)
        line([(25,38),(37,30),(30,30)], AQUA, 3)
    elif name == "trail":
        poly([(29,46),(29,18),(34,16),(34,46)], STONE)
        poly([(18,20),(39,20),(46,25),(39,30),(18,30)], BRASS)
        poly([(20,33),(38,33),(38,38),(20,38),(15,36)], "#a38962")
    elif name == "farm":
        for x in (19,31,43): poly([(x-2,44),(x-2,24),(x,19),(x+2,24),(x+2,44)], BRASS)
        line([(17,30),(45,30)], CREAM, 3)
        line([(17,37),(45,37)], CREAM, 3)
    elif name == "lagoon":
        for y in (31,38): line([(16,y),(22,y-2),(29,y),(36,y+2),(47,y-1)], AQUA)
        line([(32,32),(32,22),(38,17)], MOSS, 3)
        poly([(35,22),(37,16),(43,13),(42,19)], MOSS)
    elif name == "wallow":
        poly([(15,36),(20,25),(30,20),(41,23),(48,31),(47,38),(40,39),(36,35),(24,35),(22,41),(18,41)], "#c79e72")
        line([(26,39),(32,40),(42,40)], "#ead59a")
        oval((39,26,42,29), INK)
    elif name == "roost":
        poly([(17,44),(22,29),(30,18),(41,17),(49,24),(47,34),(41,27),(34,28),(31,37),(24,46)], RUST)
        line([(22,35),(31,25),(42,23)], CREAM, 2)
        oval((36,20,39,23), INK)
    elif name == "den":
        for x,y in [(20,23),(30,18),(40,20)]: poly([(x-2,y),(x+3,y-2),(x+1,y+14),(x-5,y+20)], RUST)
    elif name in ("peer","peer-pvp"):
        oval((27,18,38,29), AQUA)
        poly([(19,43),(21,35),(27,31),(38,31),(44,36),(46,43)], AQUA)
        if name=="peer-pvp": line([(19,47),(44,47)], "#f69073", 3)
    elif name=="parked":
        poly([(18,25),(25,29),(34,32),(42,23),(48,27),(43,38),(33,42),(23,38)], BRASS)
        line([(24,36),(25,44),(32,44),(34,39)], STONE)
    elif name=="safe":
        poly([(32,16),(46,21),(43,35),(38,41),(32,46),(24,40),(19,32),(18,21)], MOSS)
        line([(24,30),(29,36),(39,25)], INK, 3)
    elif name=="pvp":
        for x in [0,1]:
            flip=lambda p:[(64-u if x else u,v) for u,v in p]
            poly(flip([(21,16),(25,19),(41,38),(38,40),(21,23)]), STONE)
            line(flip([(34,40),(41,34)]), RUST, 3)
            line(flip([(38,39),(43,44)]), BRASS, 3)
    elif name=="elite":
        poly([(17,23),(25,29),(32,18),(39,29),(47,23),(43,41),(21,41)], BRASS)
    elif name=="target":
        oval((19,19,45,45), RUST);oval((24,24,40,40), INK);oval((29,29,35,35), CREAM)
    elif name=="creature":
        for xy in [(19,20,25,27),(28,17,34,24),(38,20,44,27)]: oval(xy,MOSS)
        poly([(20,40),(25,29),(35,27),(44,39),(38,43),(31,40),(25,43)], MOSS)
    return image.resize((TILE, TILE), Image.Resampling.LANCZOS)


def main():
    names = "farm stable lodge passage lagoon wallow roost den trail player peer peer-pvp parked safe pvp elite target creature".split()
    names.extend(SERVICES)
    OUT.mkdir(exist_ok=True, parents=True)
    atlas = Image.new("RGBA", (TILE * 6, TILE * math.ceil(len(names) / 6)))
    for index, name in enumerate(names):
        painted = icon(name)
        painted.save(OUT / f"{name}.png", optimize=True)
        atlas.paste(painted, (index % 6 * TILE, index // 6 * TILE))
    atlas.save(OUT / "atlas.png", optimize=True)
    (OUT / "index.json").write_text(json.dumps(names) + "\n")


if __name__ == "__main__":
    main()
