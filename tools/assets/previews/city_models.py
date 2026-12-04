"""Render the sixteen service buildings from their published GLBs in one studio session."""

import sys
from pathlib import Path

import bpy

TOOLS = Path(__file__).resolve().parents[1]
ROOT = TOOLS.parents[1]
sys.path.insert(0, str(TOOLS))
from generators.explorer_city.catalog import BUILDINGS

from previews import titan_study as study


def main():
    dest = Path(sys.argv[sys.argv.index("--") + 1])
    dest.mkdir(parents=True, exist_ok=True)
    scene, cam = study.setup((608, 400), 12)
    scene.render.resolution_x = 608
    scene.render.resolution_y = 400
    scene.render.image_settings.file_format = "PNG"
    scene.render.film_transparent = False
    scene.world.node_tree.nodes["Background"].inputs["Strength"].default_value = 0.88
    ids = [
        "outpost_vault_a",
        "city_resource_market_a",
        "city_player_market_a",
        "city_frontier_apothecary_a",
        "city_weapon_workshop_a",
        "city_frontier_forge_a",
        "city_mount_artisan_a",
        "outpost_stable_a",
        "outpost_lodge_a",
        "city_clan_hall_a",
        "city_expedition_center_a",
        "city_explorer_tavern_a",
        "city_resource_farm_a",
        "city_training_ground_a",
        "city_ancestral_museum_a",
        "city_world_event_center_a",
    ]
    assert set(ids) == {f"city_{k}_a" for k in BUILDINGS} | {
        "outpost_vault_a",
        "outpost_lodge_a",
        "outpost_stable_a",
        "city_resource_farm_a",
    }
    selected = sys.argv[sys.argv.index("--") + 2 :]
    for asset in selected or ids:
        if asset not in ids:
            raise ValueError(f"Unknown city model {asset}")
        objects_before = set(bpy.data.objects)
        model = study.load(asset, group="environment")
        # The older bank was authored on Blender +Y; keep its public face in the photograph.
        direction = (0.38, 1 if asset == "outpost_vault_a" else -1, 0.33)
        study.frame_model(cam, model, direction, 608 / 400, 1.13)
        scene.render.filepath = str(dest / (asset + ".png"))
        bpy.ops.render.render(write_still=True)
        for obj in set(bpy.data.objects) - objects_before:
            bpy.data.objects.remove(obj, do_unlink=True)
        bpy.ops.outliner.orphans_purge(do_recursive=True)


if __name__ == "__main__":
    main()
