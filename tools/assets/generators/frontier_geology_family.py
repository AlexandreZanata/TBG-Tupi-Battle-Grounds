"""Template declarations for `generators/frontier_geology` (pure Python, imported outside Blender).

Seamless Frontier stage 2 biome rocks: one template per landform. `size_m` is the
footprint diameter, `height_ratio` the height over that diameter, `cover` the amount of
sand, ash or snow settled on the up-facing surfaces, `stone_*` the sRGB base colour.
"""

FORMS = {
    # template: form, sculpt voxel per metre of size, LOD triangle targets, baked texture edge
    "geology_mesa_v1": {"form": "mesa", "voxel": 1 / 120, "triangles": (5600, 2600, 1100, 420), "texture_px": 1024,
                        "size": (5.0, 14.0, 9.0), "height_ratio": (0.35, 0.9, 0.6)},
    "geology_hoodoo_v1": {"form": "hoodoo", "voxel": 1 / 110, "triangles": (4400, 2000, 900, 360), "texture_px": 1024,
                          "size": (2.5, 8.0, 4.0), "height_ratio": (0.8, 1.8, 1.25)},
    "geology_basalt_v1": {"form": "basalt", "voxel": 1 / 150, "triangles": (6000, 2800, 1200, 480), "texture_px": 1024,
                          "size": (2.5, 8.0, 4.5), "height_ratio": (0.5, 1.4, 0.9)},
    "geology_snowcap_v1": {"form": "snowcap", "voxel": 1 / 110, "triangles": (2600, 1200, 520), "texture_px": 1024,
                           "size": (1.0, 4.0, 2.4), "height_ratio": (0.6, 0.6, 0.6)},
    "geology_cinder_v1": {"form": "cinder", "voxel": 1 / 100, "triangles": (2200, 1000, 440), "texture_px": 1024,
                          "size": (0.8, 3.5, 1.8), "height_ratio": (0.55, 0.55, 0.55)},
    # Far cluster: a whole outcrop of slabs and talus in one low-triangle mesh, single level.
    "geology_outcrop_v1": {"form": "outcrop", "voxel": 1 / 110, "triangles": (900,), "texture_px": 512,
                           "size": (10.0, 40.0, 22.0), "height_ratio": (0.15, 0.45, 0.3)},
}


def template_name(form):
    return form


def _template(spec):
    shape = {
        "size_m": spec["size"],
        "height_ratio": spec["height_ratio"],
        "cover": (0.0, 1.0, 0.5),
        "stone_r": (0.0, 1.0, 0.5),
        "stone_g": (0.0, 1.0, 0.45),
        "stone_b": (0.0, 1.0, 0.4),
    }
    return {"type": "environment", "rig": None, "sections": {"shape": shape}, "bones": [], "animations": {},
            "loops": [], "sockets": {}, "markers": {}, "aabb": None}


TEMPLATES = {name: _template(spec) for name, spec in FORMS.items()}
LOD_COUNTS = {name: len(spec["triangles"]) for name, spec in FORMS.items()}
