"""Template declarations for `generators/prehistoric_flora` (pure Python, imported outside Blender).

One template per ENV08 plant family. Variants a/b/c differ by seed (geometry) and by the
presentation parameters below; the family atlas design is shared and only tinted.
"""

# (minimum, maximum, default) height in metres per family; the anatomy breaks outside it.
HEIGHTS = {
    "brachyphyllum": (6.0, 12.0, 9.0),
    "ginkgoites": (6.0, 13.0, 9.5),
    "nilssonia": (0.9, 2.4, 1.6),
    "williamsonia": (2.0, 4.6, 3.2),
    "tempskya": (2.6, 6.0, 4.2),
    "weichselia": (1.0, 2.6, 1.8),
    "equisetites": (0.9, 3.2, 2.0),
    "cladophlebis": (0.4, 1.4, 0.85),
    "lycopodites": (0.08, 0.4, 0.2),
    "archaefructus": (0.3, 0.9, 0.55),
}
FAMILIES = tuple(HEIGHTS)


def template_name(family):
    return f"flora_{family}_v1"


def _template(family):
    shape = {
        "height_m": HEIGHTS[family],
        "width_scale": (0.75, 1.3, 1.0),
        "density": (0.6, 1.4, 1.0),
        "curvature": (0.0, 1.0, 0.5),
        "leaf_age": (0.0, 1.0, 0.45),
        "tint_r": (0.8, 1.2, 1.0),
        "tint_g": (0.8, 1.2, 1.0),
        "tint_b": (0.8, 1.2, 1.0),
    }
    return {"type": "environment", "rig": None, "sections": {"shape": shape}, "bones": [], "animations": {},
            "loops": [], "sockets": {}, "markers": {}, "aabb": None}


TEMPLATES = {template_name(family): _template(family) for family in FAMILIES}
