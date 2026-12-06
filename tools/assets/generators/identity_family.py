"""Living Identity family constants, importable without Blender (ADR-0047, ART-016).

One canonical human (`identity_human`) on `humanoid_v2`, built once at the neutral recipe, and one
small skinned module per hair or beard style. Catalog ids come from `content/appearance/catalog.json`;
a catalog may append entries but never reorders them, so this table only grows.
"""

import json
from pathlib import Path

from generators.identity.wear import catalog as wear_catalog

TEMPLATE = "identity_human_v1"
MODULE_TEMPLATE = "identity_module_v1"
FAMILY_ID = "identity_human"
CATALOG = Path(__file__).resolve().parents[3] / "content" / "appearance" / "catalog.json"

# The survivor pipeline's outfit 6 is the plain starter: belted sleeveless tunic, trousers and boots, a
# bald scalp, no brows, stubble, paint or freckles (those are overlay layers and modules).
OUTFIT = 6
REFERENCE_HEIGHT_M = 1.75
# Neutral anatomy for the survivor pilot. Jaw, nose and muscularity are the face chart's canonical head
# (`survivor.head.CANONICAL`), so every facial pigment and the baked relief sit on their features.
NEUTRAL_ANATOMY = {
    "height_m": 1.75, "shoulder_scale": 1.0, "hip_scale": 1.0, "build": 1.0, "survivor": 1.0,
    "muscularity": 0.56, "face_width": 1.0, "jaw_width": 1.035, "nose_length": 1.03, "stubble": 0.0,
    "female": 0.0, "age": 0.30, "brow_set": 0.0, "mouth_set": 0.0, "asymmetry": 0.0,
}

# Joints a module may be skinned to, with their parents (a subset of `humanoid_v2`, ART-016-I04).
MODULE_PARENTS = {"root": None, "pelvis": "root", "spine_01": "pelvis", "spine_02": "spine_01",
                  "spine_03": "spine_02", "neck": "spine_03", "head": "neck"}

# Hair styles drawn only as overlay layers (`scalp.shaved`, `scalp.buzz`); every other style is a module.
LAYER_ONLY_HAIR = ("shaved", "buzz")
# Beard styles drawn only as overlay layers (`stubble.<id>`); `none` draws nothing.
LAYER_ONLY_BEARD = ("none", "light_stubble", "heavy_stubble")
# Proposed module budgets (ART-016 evidence).
HAIR_TRIANGLES = 50000
BEARD_TRIANGLES = 22000
MODULE_LOD1_TRIANGLES = 1200
MODULE_TRIANGLES = max(HAIR_TRIANGLES, BEARD_TRIANGLES)


def catalog():
    return json.loads(CATALOG.read_text(encoding="utf-8"))


def hair_styles():
    return [entry["id"] for entry in catalog()["hair_styles"]]


def beard_styles():
    return [entry["id"] for entry in catalog()["beard_styles"]]


def module_ids():
    """(module id, registry asset id, kind, style) for every style that has geometry, in catalog order."""
    rows = [(f"hair.{style}", f"identity_hair_{style}", "hair", style)
            for style in hair_styles() if style not in LAYER_ONLY_HAIR]
    rows += [(f"beard.{style}", f"identity_beard_{style}", "beard", style)
             for style in beard_styles() if style not in LAYER_ONLY_BEARD]
    # ADR-0056 wear modules whose recipes exist, in visual order (ART-017).
    return rows + wear_catalog.module_rows()
