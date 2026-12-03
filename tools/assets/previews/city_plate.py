"""Assemble the one-page architectural plate from the sixteen real Blender views."""

import argparse
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

ROWS = (
    (
        ("outpost_vault_a", "Explorer Bank"),
        ("city_resource_market_a", "Resource Market"),
        ("city_player_market_a", "Players’ Exchange"),
        ("city_frontier_apothecary_a", "Frontier Apothecary"),
    ),
    (
        ("city_weapon_workshop_a", "Weapons Workshop"),
        ("city_frontier_forge_a", "Frontier Forge"),
        ("city_mount_artisan_a", "Mount Artisan"),
        ("outpost_stable_a", "Mount Stable"),
    ),
    (
        ("outpost_lodge_a", "Explorer Lodge"),
        ("city_clan_hall_a", "Clan Hall"),
        ("city_expedition_center_a", "Expedition Center"),
        ("city_explorer_tavern_a", "Explorer Tavern"),
    ),
    (
        ("city_resource_farm_a", "Resource Farm"),
        ("city_training_ground_a", "Training Grounds"),
        ("city_ancestral_museum_a", "Ancestral Museum"),
        ("city_world_event_center_a", "World Event Center"),
    ),
)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("renders", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    margin, gap, cell, photo, caption = 44, 12, 432, 284, 49
    width = 2 * margin + 4 * cell + 3 * gap
    height = 123 + 4 * (photo + caption) + 3 * gap + margin
    sheet = Image.new("RGB", (width, height), "#1c2829")
    draw = ImageDraw.Draw(sheet)
    serif = "/usr/share/fonts/truetype/dejavu/DejaVuSerif.ttf"
    sans = "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf"
    title = ImageFont.truetype(serif, 46)
    desc = ImageFont.truetype(sans, 17)
    label = ImageFont.truetype(sans, 20)
    draw.text((margin, 21), "Explorer City", font=title, fill="#f5e7cc")
    draw.text((margin, 81), "ARCHITECTURE  /  PUBLIC BUILDINGS", font=desc, fill="#d9b582")
    for row, assets in enumerate(ROWS):
        for col, (asset, name) in enumerate(assets):
            x = margin + col * (cell + gap)
            y = 123 + row * (photo + caption + gap)
            with Image.open(args.renders / (asset + ".png")) as src:
                sheet.paste(src.convert("RGB").resize((cell, photo), Image.Resampling.LANCZOS), (x, y))
            draw.rectangle((x, y + photo, x + cell - 1, y + photo + caption - 1), fill="#293435")
            draw.text((x + 14, y + photo + 11), name, font=label, fill="#f5e7cc")
    args.output.parent.mkdir(exist_ok=True, parents=True)
    sheet.save(args.output, quality=92, optimize=True, progressive=True)


if __name__ == "__main__":
    main()
