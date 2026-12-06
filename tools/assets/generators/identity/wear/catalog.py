"""The wear view of the gameplay catalog for the factory: wearable items, slot budgets, hidden regions,
layers and the joint set every wear module is skinned to (ADR-0056, ART-017).

Plain Python, so the generator, the canonical's anchor step and the validators share one table. Gameplay
values (slot, visual, hides, hair, dye flag) are read from `content/backend/items/items.json`, never
from assets (ART-017-I04).
"""

import json
from functools import lru_cache
from pathlib import Path

from generators import humanoid_family

ROOT = Path(__file__).resolve().parents[5]
ITEMS = ROOT / "content" / "backend" / "items" / "items.json"
RECIPES = ROOT / "asset_source" / "equipment"
TEMPLATE = "identity_wear_v1"
ASSET_PREFIX = "wear_"
MODULE_PREFIX = "wear."

# ART-017 budgets (LOD 0, LOD 1 triangles) by the item's slot.
BUDGETS = {
    "chest": (4500, 800), "legs": (3500, 600), "back": (3500, 600), "backpack": (3500, 600),
    "head": (2500, 400), "shoulders": (2000, 400), "arms": (1600, 300), "feet": (1600, 300),
    "hands": (1200, 250), "waist": (1200, 250), "utility": (1200, 250), "amulet": (800, 150),
}

# ART-017 hidden regions: the client drops body triangles whose three vertices are dominated by these.
_DIGITS = ("thumb", "index", "middle", "ring", "pinky")
HIDDEN = {
    "torso": ("spine_02", "spine_03", "clavicle_l", "clavicle_r"),
    "belly": ("spine_01",),
    "hips": ("pelvis",),
    "upper_arms": ("upperarm_l", "upperarm_r"),
    "forearms": ("forearm_l", "forearm_r"),
    "hands": ("hand_l", "hand_r") + tuple(f"{digit}_{k:02d}_{side}" for digit in _DIGITS for k in (1, 2, 3)
                                          for side in "lr"),
    "thighs": ("thigh_l", "thigh_r"),
    "shins": ("shin_l", "shin_r"),
    "feet": ("foot_l", "foot_r", "toe_l", "toe_r"),
}

# The equipment bone ceiling is 50 (ART-010 config) and `humanoid_v2` has 53 joints: wear modules drop the
# distal phalanges of the ring and little fingers, whose glove tips ride the middle phalanx instead.
DROPPED = {f"{digit}_03_{side}": f"{digit}_02_{side}" for digit in ("ring", "pinky") for side in "lr"}
JOINTS = [name for name in humanoid_family.PARENTS if name not in DROPPED]
PARENTS = {name: humanoid_family.PARENTS[name] for name in JOINTS}

# Margins of ART-017 (metres).
OFFSET_M = 0.004
PENETRATION_P95_M = 0.003
COVER_MARGIN_M = 0.015
EYE_CLEARANCE_M = 0.040
# Head-slot pieces may carry the head joint only (first-person mask, ART-017 Head).
HEAD_JOINTS = ("head",)


@lru_cache(maxsize=1)
def _items():
    return json.loads(ITEMS.read_text(encoding="utf-8"))["items"]


def wearables():
    """{item id: item} for every item with a `wear` block, in catalog order."""
    return {item["id"]: item for item in _items() if item.get("wear")}


def modelled():
    """Items whose wear block names a visible module (`visual > 0`), by visual ordinal."""
    rows = [item for item in wearables().values() if item["wear"]["visual"] > 0]
    return sorted(rows, key=lambda item: item["wear"]["visual"])


def item_for_visual(visual):
    for item in modelled():
        if item["wear"]["visual"] == int(visual):
            return item
    raise ValueError(f"no wearable item has visual {visual}")


def asset_id(item_id):
    return f"{ASSET_PREFIX}{item_id}"


def module_rows():
    """(module id, asset id, kind, item id) for every modelled item that has a recipe, in visual order."""
    return [(f"{MODULE_PREFIX}{item['id']}", asset_id(item["id"]), "wear", item["id"])
            for item in modelled() if (RECIPES / f"{asset_id(item['id'])}.json").is_file()]


def budget(item):
    return BUDGETS[item["wear"]["slot"]]


def hidden_joints(item):
    """Joint names whose body triangles the client drops under this item."""
    return {joint for region in item["wear"]["hides"] for joint in HIDDEN[region]}
