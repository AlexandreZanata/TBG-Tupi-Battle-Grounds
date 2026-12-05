"""Shared look definitions of the identity evidence tools: slider mixing like the client and the
combined extremes every sheet and check uses (ART-016-I02). Plain Python."""

from pathlib import Path

CATALOG = Path(__file__).resolve().parents[3] / "content/appearance/catalog.json"
BULK, BULK_BUDGET = ("body.mass+", "body.fat+", "body.muscle+"), 1.6
ABDOMEN, ABDOMEN_BUDGET = ("body.fat+", "body.belly+"), 1.5
BODY_SLIDERS = ("mass", "fat", "muscle", "shoulders", "chest", "belly", "waist", "hips", "arms", "legs", "neck")


def body_mix(**sliders):
    """Signed body slider values (-1..1) -> target weights, harmonized like the client (shape.rs)."""
    weights = {f"body.{name}{'+' if value > 0 else '-'}": abs(value) for name, value in sliders.items() if value}
    for group, budget in ((BULK, BULK_BUDGET), (ABDOMEN, ABDOMEN_BUDGET)):
        total = sum(weights.get(name, 0.0) for name in group)
        if total > budget:
            for name in group:
                if name in weights:
                    weights[name] *= budget / total
    return weights


def face_mix(values):
    """Catalog face values (0..100, 50 neutral) -> target weights."""
    return {f"face.{name}{'+' if value > 50 else '-'}": abs(value - 50) / 50 for name, value in values.items()
            if value != 50}


COMBOS = {
    "all plus": {name: 1 for name in BODY_SLIDERS},
    "all minus": {name: -1 for name in BODY_SLIDERS},
    "heavy soft": {"fat": 1, "belly": 1, "mass": 0.6, "muscle": -1, "waist": 1, "chest": 1},
    "lean strong": {"muscle": 1, "fat": -1, "shoulders": 1, "waist": -1, "arms": 1, "legs": 1, "neck": 1},
    "pear": {"hips": 1, "legs": 1, "shoulders": -1, "chest": -1, "waist": -0.5},
    "wedge": {"shoulders": 1, "chest": 1, "hips": -1, "waist": -1, "arms": 1, "mass": 1},
    "frail": {"mass": -1, "muscle": -1, "fat": -1, "neck": -1, "arms": -1, "legs": -1},
    "mixed": {"fat": 1, "muscle": 1, "belly": -1, "waist": -1, "hips": 1, "shoulders": -1, "neck": 1, "arms": -1,
              "legs": 1},
}
