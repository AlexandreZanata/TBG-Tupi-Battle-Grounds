"""Render crisp 256x256 studio RGBA UI portrait PNGs directly from published GLBs.

Usage:
  blender --background --factory-startup --python tools/assets/previews/render_icons.py -- \
      [--gpu] [--size 256] [--field-kit] [--only <name> ...]
"""

import math
import sys
from pathlib import Path

import bpy
from mathutils import Vector

REPO = Path(__file__).resolve().parents[3]
ASSETS = REPO / "assets"
OUT = ASSETS / "ui" / "icons"

# (icon_name, glb_relative_path, camera_direction_blender, zoom_factor, target_z_bias)
ICONS = [
    ("bag_hunter_satchel", "equipment/bag_hunter_satchel/lod0.glb", (0.58, -1.0, 0.28), 2.15, 0.02),
    ("bag_explorer_pack", "equipment/bag_explorer_pack/lod0.glb", (0.58, -1.0, 0.26), 2.15, 0.02),
    ("explorer_torch", "equipment/explorer_torch/lod0.glb", (0.62, -1.0, 0.34), 1.98, 0.0),
    ("resin_torch", "equipment/resin_torch/lod0.glb", (0.58, -1.0, 0.39), 1.98, 0.0),
    ("clay_oil_lamp", "equipment/clay_oil_lamp/lod0.glb", (1.0, -0.75, 0.72), 2.05, 0.0),
    ("frontier_belt_lantern", "equipment/frontier_belt_lantern/lod0.glb", (0.58, -1.0, 0.30), 2.05, 0.0),
    ("saddle_lantern", "equipment/saddle_lantern/lod0.glb", (0.70, -1.0, 0.35), 2.05, 0.0),
    ("portable_campfire", "environment/portable_campfire/lod0.glb", (0.76, -1.0, 0.83), 2.05, 0.0),
    ("besta_tupi", "equipment/besta_tupi/lod0.glb", (-0.82, -0.42, 0.36), 1.95, 0.0),
    ("bacamarte_silex", "equipment/bacamarte_silex/lod0.glb", (-0.88, -0.34, 0.24), 1.88, 0.0),
    # Starter-path apprentice recolours share their originals' geometry and framing.
    ("besta_aprendiz", "equipment/besta_aprendiz/lod0.glb", (-0.82, -0.42, 0.36), 1.95, 0.0),
    ("bacamarte_aprendiz", "equipment/bacamarte_aprendiz/lod0.glb", (-0.88, -0.34, 0.24), 1.88, 0.0),
    ("carabina_explorador", "equipment/carabina_explorador/lod0.glb", (-0.90, -0.30, 0.22), 1.80, 0.0),
    ("pistola_silex_dupla", "equipment/pistola_silex_dupla/lod0.glb", (-0.78, -0.52, 0.32), 1.86, 0.0),
    ("arco_longo_ipe", "equipment/arco_longo_ipe/lod0.glb", (-0.84, -0.44, 0.16), 1.88, 0.0),
    ("arco_explorador", "equipment/arco_explorador/lod0.glb", (-0.84, -0.44, 0.16), 1.88, 0.0),
    ("mosquete_cacador_alfa", "equipment/mosquete_cacador_alfa/lod0.glb", (-0.90, -0.32, 0.22), 1.78, 0.0),
    # ECO05: the raptor bone barding, seen from the front quarter so both flanks show.
    ("raptor_bone_barding", "equipment/raptor_bone_barding/lod0.glb", (0.70, -0.95, 0.42), 1.95, 0.0),
    ("raptor_forest", "creatures/raptor_forest/lod0.glb", (0.85, -0.82, 0.26), 1.95, 0.04),
    ("carnotaurus_forest", "creatures/carnotaurus_forest/lod0.glb", (0.85, -0.85, 0.24), 1.95, 0.04),
    ("carnotaurus_crimson", "creatures/carnotaurus_crimson/lod0.glb", (0.85, -0.85, 0.24), 1.95, 0.04),
    ("carnotaurus_obsidian", "creatures/carnotaurus_obsidian/lod0.glb", (0.85, -0.85, 0.24), 1.95, 0.04),
    ("ankylosaurus_moss", "creatures/ankylosaurus_moss/lod0.glb", (0.88, -0.88, 0.32), 2.00, 0.02),
    ("ankylosaurus_iron", "creatures/ankylosaurus_iron/lod0.glb", (0.88, -0.88, 0.32), 2.00, 0.02),
    ("ankylosaurus_ember", "creatures/ankylosaurus_ember/lod0.glb", (0.88, -0.88, 0.32), 2.00, 0.02),
    # Auto-Farm species portraits
    ("species_capybara_juvenile", "creatures/capybara/lod0.glb", (0.78, -0.92, 0.24), 1.65, 0.04),
    ("species_capybara", "creatures/capybara/lod0.glb", (0.84, -0.88, 0.26), 1.85, 0.03),
    ("species_capybara_elder", "creatures/capybara_elder/lod0.glb", (0.84, -0.88, 0.28), 1.88, 0.03),
    ("species_toxodon", "creatures/toxodon/lod0.glb", (0.86, -0.86, 0.28), 1.92, 0.04),
    ("species_toxodon_ancestral", "creatures/toxodon_ancestral/lod0.glb", (0.86, -0.86, 0.30), 1.92, 0.04),
    ("species_terror_bird", "creatures/terror_bird/lod0.glb", (0.82, -0.92, 0.20), 1.82, 0.01),
    ("species_terror_bird_alpha", "creatures/terror_bird_alpha/lod0.glb", (0.82, -0.92, 0.20), 1.82, 0.01),
    ("species_irritator", "creatures/irritator/lod0.glb", (0.84, -0.84, 0.22), 1.88, 0.03),
    ("species_irritator_alpha", "creatures/irritator_alpha/lod0.glb", (0.84, -0.84, 0.22), 1.88, 0.03),
    ("species_megatherium", "creatures/megatherium/lod0.glb", (0.86, -0.86, 0.26), 1.90, 0.04),
    ("species_megatherium_alpha", "creatures/megatherium_alpha/lod0.glb", (0.86, -0.86, 0.26), 1.90, 0.04),
    ("species_forest_creature", "creatures/raptor_forest_c/lod0.glb", (0.85, -0.85, 0.30), 1.90, 0.03),
    # ADR-0042 Prehistoric Wildlife portraits, from the front quarter; long tails need a tighter zoom.
    ("species_gasparinisaura", "creatures/gasparinisaura/lod0.glb", (0.84, -0.88, 0.24), 1.62, 0.03),
    ("species_jakapil", "creatures/jakapil/lod0.glb", (0.84, -0.88, 0.26), 1.62, 0.03),
    ("species_buitreraptor", "creatures/buitreraptor/lod0.glb", (0.84, -0.88, 0.22), 1.58, 0.03),
    ("species_mussaurus", "creatures/mussaurus/lod0.glb", (0.84, -0.88, 0.24), 1.66, 0.03),
    ("species_bauruemys", "creatures/bauruemys/lod0.glb", (0.84, -0.88, 0.34), 1.70, 0.03),
    ("species_campinasuchus", "creatures/campinasuchus/lod0.glb", (0.84, -0.88, 0.28), 1.62, 0.03),
    ("species_austroraptor", "creatures/austroraptor/lod0.glb", (0.84, -0.88, 0.22), 1.58, 0.03),
    ("species_stegouros", "creatures/stegouros/lod0.glb", (0.84, -0.88, 0.32), 1.66, 0.03),
    ("species_secernosaurus", "creatures/secernosaurus/lod0.glb", (0.84, -0.88, 0.26), 1.66, 0.03),
    ("species_aucasaurus", "creatures/aucasaurus/lod0.glb", (0.84, -0.88, 0.22), 1.64, 0.03),
    ("species_aucasaurus_alpha", "creatures/aucasaurus_alpha/lod0.glb", (0.84, -0.88, 0.22), 1.64, 0.03),
    # ADR-0071 Creature Lab expansion portraits (released species), in public ordinal order.
    ("species_ubirajara", "creatures/ubirajara/lod0.glb", (0.84, -0.88, 0.24), 1.64, 0.03),
    ("species_protocyon", "creatures/protocyon/lod0.glb", (0.84, -0.88, 0.24), 1.64, 0.03),
    ("species_hippidion", "creatures/hippidion/lod0.glb", (0.84, -0.88, 0.24), 1.64, 0.03),
    ("species_macrauchenia", "creatures/macrauchenia/lod0.glb", (0.84, -0.88, 0.24), 1.7, 0.04),
    ("species_unenlagia", "creatures/unenlagia/lod0.glb", (0.84, -0.88, 0.24), 1.64, 0.03),
    ("species_thylacosmilus", "creatures/thylacosmilus/lod0.glb", (0.84, -0.88, 0.24), 1.64, 0.03),
    ("species_saltasaurus", "creatures/saltasaurus/lod0.glb", (0.84, -0.88, 0.24), 1.7, 0.04),
    ("species_glyptodon", "creatures/glyptodon/lod0.glb", (0.84, -0.88, 0.32), 1.64, 0.03),
    ("species_doedicurus", "creatures/doedicurus/lod0.glb", (0.84, -0.88, 0.32), 1.64, 0.03),
    ("species_amargasaurus", "creatures/amargasaurus/lod0.glb", (0.84, -0.88, 0.24), 1.7, 0.04),
    ("species_arctotherium", "creatures/arctotherium/lod0.glb", (0.84, -0.88, 0.24), 1.64, 0.03),
    ("species_notiomastodon", "creatures/notiomastodon/lod0.glb", (0.84, -0.88, 0.24), 1.7, 0.04),
    ("species_smilodon_populator", "creatures/smilodon_populator/lod0.glb", (0.84, -0.88, 0.24), 1.64, 0.03),
    # Starter herbivore mounts, one portrait per Evolution form; the crest and the frill need room.
    ("parasaurolophus_young", "creatures/parasaurolophus_young/lod0.glb", (0.84, -0.88, 0.26), 1.70, 0.04),
    ("parasaurolophus_adult", "creatures/parasaurolophus_adult/lod0.glb", (0.84, -0.88, 0.26), 1.70, 0.04),
    ("parasaurolophus_alpha", "creatures/parasaurolophus_alpha/lod0.glb", (0.84, -0.88, 0.26), 1.70, 0.04),
    ("triceratops_young", "creatures/triceratops_young/lod0.glb", (0.86, -0.86, 0.28), 1.80, 0.04),
    ("triceratops_adult", "creatures/triceratops_adult/lod0.glb", (0.86, -0.86, 0.28), 1.80, 0.04),
    ("triceratops_alpha", "creatures/triceratops_alpha/lod0.glb", (0.86, -0.86, 0.28), 1.80, 0.04),
    # Playable boss mounts & upgraded hyperrealistic colossal boss portraits
    ("tyrannosaurus_mount", "creatures/tyrannosaurus_mount/lod0.glb", (0.85, -0.85, 0.24), 1.72, 0.04),
    ("brontosaurus_mount", "creatures/brontosaurus_mount/lod0.glb", (0.82, -0.88, 0.28), 1.56, 0.05),
    ("tyrannosaurus_forest", "creatures/tyrannosaurus_forest/lod0.glb", (0.85, -0.85, 0.24), 1.83, 0.03),
    ("tyrannosaurus_russet", "creatures/tyrannosaurus_russet/lod0.glb", (0.85, -0.85, 0.24), 1.83, 0.03),
    ("tyrannosaurus_obsidian", "creatures/tyrannosaurus_obsidian/lod0.glb", (0.85, -0.85, 0.24), 1.83, 0.03),
    ("brontosaurus_fern", "creatures/brontosaurus_fern/lod0.glb", (0.82, -0.88, 0.28), 1.88, 0.04),
    ("brontosaurus_clay", "creatures/brontosaurus_clay/lod0.glb", (0.82, -0.88, 0.28), 1.88, 0.04),
    ("brontosaurus_stoneback", "creatures/brontosaurus_stoneback/lod0.glb", (0.82, -0.88, 0.28), 1.88, 0.04),
    ("species_tyrannosaurus_rex", "creatures/tyrannosaurus_rex/lod0.glb", (0.85, -0.85, 0.24), 1.72, 0.04),
    ("species_ancestral_brontosaurus", "creatures/ancestral_brontosaurus/lod0.glb", (0.82, -0.88, 0.28), 1.56, 0.05),
]

# `--field-kit`: 128 px item icons in assets/ui/field-kit, beside the raptor saddle's.
FIELD_KIT_OUT = ASSETS / "ui" / "field-kit"
FIELD_KIT = [
    ("raptor_saddle", "equipment/raptor_saddle/lod0.glb", (0.70, -0.95, 0.42), 1.95, 0.0),
    ("reinforced_saddle", "equipment/raptor_adult_saddle/lod0.glb", (0.70, -0.95, 0.42), 1.95, 0.0),
    ("carnotaurus_saddle", "equipment/carnotaurus_saddle/lod0.glb", (0.70, -0.95, 0.42), 1.95, 0.0),
    ("ankylosaurus_saddle", "equipment/ankylosaurus_saddle/lod0.glb", (0.70, -0.95, 0.42), 1.95, 0.0),
    ("parasaurolophus_saddle", "equipment/parasaurolophus_saddle/lod0.glb", (0.70, -0.95, 0.42), 1.95, 0.0),
    ("parasaurolophus_adult_saddle", "equipment/parasaurolophus_adult_saddle/lod0.glb", (0.70, -0.95, 0.42), 1.95,
     0.0),
    ("parasaurolophus_alpha_saddle", "equipment/parasaurolophus_alpha_saddle/lod0.glb", (0.70, -0.95, 0.42), 1.95,
     0.0),
    ("triceratops_saddle", "equipment/triceratops_saddle/lod0.glb", (0.70, -0.95, 0.42), 1.95, 0.0),
    ("triceratops_adult_saddle", "equipment/triceratops_adult_saddle/lod0.glb", (0.70, -0.95, 0.42), 1.95, 0.0),
    ("triceratops_alpha_saddle", "equipment/triceratops_alpha_saddle/lod0.glb", (0.70, -0.95, 0.42), 1.95, 0.0),
    ("tyrannosaurus_saddle", "equipment/tyrannosaurus_saddle/lod0.glb", (0.70, -0.95, 0.42), 1.95, 0.0),
    ("brontosaurus_saddle", "equipment/brontosaurus_saddle/lod0.glb", (0.70, -0.95, 0.42), 1.95, 0.0),
]


def _setup_studio(scene, use_gpu, size):
    scene.render.engine = "CYCLES"
    if use_gpu:
        try:
            prefs = bpy.context.preferences.addons["cycles"].preferences
            prefs.compute_device_type = "OPTIX"
            prefs.get_devices()
            if any(d.type == "OPTIX" for d in prefs.devices):
                for dev in prefs.devices:
                    dev.use = dev.type == "OPTIX"
                scene.cycles.device = "GPU"
        except Exception:
            scene.cycles.device = "CPU"
    scene.cycles.samples = 40
    scene.cycles.use_denoising = True
    scene.cycles.seed = 7
    scene.render.resolution_x = size
    scene.render.resolution_y = size
    scene.render.film_transparent = True
    scene.render.image_settings.file_format = "PNG"
    scene.render.image_settings.color_mode = "RGBA"
    scene.view_settings.view_transform = "AgX"

    world = bpy.data.worlds.new("IconStudio")
    world.use_nodes = True
    bg = world.node_tree.nodes["Background"]
    bg.inputs["Color"].default_value = (0.34, 0.39, 0.46, 1.0)
    bg.inputs["Strength"].default_value = 0.65
    scene.world = world

    # Crisp 3-point warm frontier studio lighting: key + sky fill + amber rim.
    lights = (
        ("Key", 4.2, (1.0, 0.94, 0.84), (48.0, 0.0, 32.0)),
        ("Fill", 1.5, (0.72, 0.84, 1.0), (62.0, 0.0, -75.0)),
        ("Rim", 2.2, (1.0, 0.80, 0.52), (55.0, 0.0, 195.0)),
    )
    for name, energy, color, rot in lights:
        ldata = bpy.data.lights.new(name, "SUN")
        ldata.energy = energy
        ldata.color = color
        lobj = bpy.data.objects.new(name, ldata)
        lobj.rotation_euler = tuple(math.radians(a) for a in rot)
        scene.collection.objects.link(lobj)

    cam = bpy.data.objects.new("Camera", bpy.data.cameras.new("Camera"))
    cam.data.type = "ORTHO"
    scene.collection.objects.link(cam)
    scene.camera = cam
    return cam


def _render_one(scene, cam, name, rel_path, direction, zoom, z_bias, out=OUT, keep=None):
    glb = ASSETS / rel_path
    before = set(bpy.data.objects)
    bpy.ops.import_scene.gltf(filepath=str(glb))
    added = [obj for obj in bpy.data.objects if obj not in before]
    bpy.context.view_layer.update()
    if keep:
        keep(added)
        bpy.context.view_layer.update()

    meshes = [obj for obj in added if obj.type == "MESH" and obj.visible_get() and not obj.hide_render]
    corners = [obj.matrix_world @ Vector(corner) for obj in meshes for corner in obj.bound_box]
    low = Vector(min(pt[i] for pt in corners) for i in range(3))
    high = Vector(max(pt[i] for pt in corners) for i in range(3))
    center = (low + high) * 0.5
    center.z += (high.z - low.z) * z_bias

    # Compute exact projected extents on the camera's X/Y plane for tight framing!
    view_dir = Vector(direction).normalized()
    quat = (-view_dir).to_track_quat("-Z", "Y")
    right = quat @ Vector((1.0, 0.0, 0.0))
    up = quat @ Vector((0.0, 1.0, 0.0))
    span_x = max(abs((pt - center).dot(right)) for pt in corners) * 2.0
    span_y = max(abs((pt - center).dot(up)) for pt in corners) * 2.0
    extent = max(span_x, span_y, 0.1)

    cam.data.ortho_scale = extent * (zoom / 1.80)
    cam.location = center + view_dir * max(extent * 4.0, 2.0)
    cam.rotation_euler = quat.to_euler()
    scene.render.filepath = str(out / f"{name}.png")
    bpy.ops.render.render(write_still=True)

    for obj in added:
        bpy.data.objects.remove(obj, do_unlink=True)


def main():
    args = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
    use_gpu = "--gpu" in args
    field_kit = "--field-kit" in args
    catalog, out = (FIELD_KIT, FIELD_KIT_OUT) if field_kit else (ICONS, OUT)
    size = 128 if field_kit else 256
    if "--size" in args:
        size = int(args[args.index("--size") + 1])

    selected = set(args[args.index("--only") + 1:]) if "--only" in args else set()
    if selected.difference(icon[0] for icon in catalog):
        raise ValueError("unknown icon name")
    icons = [icon for icon in catalog if not selected or icon[0] in selected]

    out.mkdir(parents=True, exist_ok=True)
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    cam = _setup_studio(scene, use_gpu, size)
    for name, rel_path, direction, zoom, z_bias in icons:
        print(f"Rendering icon {name} from {rel_path}...")
        _render_one(scene, cam, name, rel_path, direction, zoom, z_bias, out)
    print(f"Rendered {len(icons)} UI icons into {out}")


if __name__ == "__main__":
    main()
