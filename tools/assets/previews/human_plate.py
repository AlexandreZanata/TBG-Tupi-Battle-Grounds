"""Assemble independent Blender PNG evidence without changing the crop or retouching the meshes."""

import argparse
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont


def font(points, heading=False):
    name = "DejaVuSerif.ttf" if heading else "DejaVuSans.ttf"
    return ImageFont.truetype(name, points)


def plate(title, columns, rows, output, size=360):
    margin, gutter = 28, 8
    canvas = Image.new(
        "RGB",
        (margin * 2 + len(columns) * (size + gutter) - gutter, 106 + len(rows) * (size + 33) + margin),
        "#192020",
    )
    draw = ImageDraw.Draw(canvas)
    draw.text((margin, 14), title, font=font(31, True), fill="#eee7d8")
    for i, (caption, folder) in enumerate(columns):
        x = margin + i * (size + gutter)
        draw.text((x, 67), caption, font=font(19), fill="#d8b183")
        for j, (file, label) in enumerate(rows):
            y = 100 + j * (size + 33)
            with Image.open(folder / (file + ".png")) as image:
                canvas.paste(image.convert("RGB").resize((size, size), Image.Resampling.LANCZOS), (x, y))
            if i == 0:
                draw.text((x, y + size + 4), label, font=font(15), fill="#c8ccbf")
    output.parent.mkdir(parents=True, exist_ok=True)
    canvas.save(output, quality=93, method=6)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("evidence", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    root = args.evidence
    out = args.output
    directions = [
        ("A · Frontier Explorer", root / "proposals/A"),
        ("B · Tribal Warrior", root / "proposals/B"),
        ("C · Wilderness Hunter", root / "proposals/C"),
    ]
    plate(
        "TBG Origins — propostas do sobrevivente",
        directions,
        [("three-quarter", "Silhueta"), ("face", "Rosto")],
        out / "propostas.webp",
        430,
    )
    pair = [("Humano original", root / "baseline-soft"), ("Frontier Explorer", root / "proposals/A")]
    for name, rows in [
        ("vistas", [("front", "Frente"), ("side", "Perfil"), ("rear", "Costas")]),
        (
            "anatomia",
            [("face", "Rosto"), ("hand", "Mão"), ("clothing", "Traje"), ("wireframe", "Topologia")],
        ),
        ("movimento", [("walk", "Marcha"), ("run", "Corrida"), ("mounted", "Raptor e sela")]),
        ("acoes", [("aim", "Mira"), ("shoot", "Disparo"), ("reload", "Recarga")]),
    ]:
        plate("TBG Origins — comparação", pair, rows, out / (name + ".webp"))
    plate(
        "TBG Origins — níveis de detalhe",
        [
            (k, root / d)
            for k, d in [
                ("Otimizado · LOD 0", "proposals/A"),
                ("Distante · LOD 1", "lod1"),
                ("Experimental", "experimental"),
            ]
        ],
        [("three-quarter", "Corpo"), ("face", "Rosto")],
        out / "densidades.webp",
        310,
    )


if __name__ == "__main__":
    main()
