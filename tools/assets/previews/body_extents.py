"""Measure each character and creature model's horizontal extents for collision audits.

The authoritative collider is a circle around the model origin; this prints how far the
published mesh actually reaches from that origin in the `Idle` pose (frame 0, armature
deformed): half-width (|x|), front (+z, glTF forward) and back (-z), for the whole body and
for a torso band at 25-80 % of the height, plus the half-width in 10 cm slices along the
body axis for the torso band (`slices`) and the whole body (`full_slices`), which
`fit_body_capsules.py` turns into contact capsules. Scales
follow `presentation_scale` in the client: evolution forms and juveniles use their footprint
ratio, everything else 1.0. Run:

blender --background --factory-startup --python tools/assets/previews/body_extents.py -- \
    assets mesh_extents.json
"""

import json
import sys
from pathlib import Path

import bpy

# (name, model under the asset root, presentation scale)
TARGETS = (
    ("human_base", "characters/human_base/lod0.glb", 1.0),
    ("frontier_soldier", "characters/frontier_soldier/lod0.glb", 1.0),
    ("relic_scout", "characters/relic_scout/lod0.glb", 1.0),
    ("farmer_carter", "characters/farmer_carter/lod0.glb", 1.0),
    ("farmer_grower", "characters/farmer_grower/lod0.glb", 1.0),
    ("farmer_storekeeper", "characters/farmer_storekeeper/lod0.glb", 1.0),
    ("raptor_forest_starter", "creatures/raptor_forest/lod0.glb", 1.0),
    ("raptor_forest_adult", "creatures/raptor_forest/lod0.glb", 46.0 / 40.0),
    ("raptor_forest_alpha", "creatures/raptor_forest/lod0.glb", 52.0 / 40.0),
    ("carnotaurus_forest", "creatures/carnotaurus_forest/lod0.glb", 1.0),
    ("ankylosaurus_moss", "creatures/ankylosaurus_moss/lod0.glb", 1.0),
    ("capybara", "creatures/capybara/lod0.glb", 1.0),
    ("capybara_juvenile", "creatures/capybara/lod0.glb", 28.0 / 40.0),
    ("capybara_elder", "creatures/capybara_elder/lod0.glb", 1.0),
    ("toxodon", "creatures/toxodon/lod0.glb", 1.0),
    ("toxodon_ancestral", "creatures/toxodon_ancestral/lod0.glb", 1.0),
    ("terror_bird", "creatures/terror_bird/lod0.glb", 1.0),
    ("terror_bird_alpha", "creatures/terror_bird_alpha/lod0.glb", 1.0),
    ("irritator", "creatures/irritator/lod0.glb", 1.0),
    ("irritator_alpha", "creatures/irritator_alpha/lod0.glb", 1.0),
    ("megatherium", "creatures/megatherium/lod0.glb", 1.0),
    ("megatherium_alpha", "creatures/megatherium_alpha/lod0.glb", 1.0),
    ("tyrannosaurus_rex", "creatures/tyrannosaurus_rex/lod0.glb", 1.0),
    ("ancestral_brontosaurus", "creatures/ancestral_brontosaurus/lod0.glb", 1.0),
    ("tyrannosaurus_mount", "creatures/tyrannosaurus_mount/lod0.glb", 1.0),
    ("brontosaurus_mount", "creatures/brontosaurus_mount/lod0.glb", 1.0),
    ("buitreraptor", "creatures/buitreraptor/lod0.glb", 1.0),
    ("austroraptor", "creatures/austroraptor/lod0.glb", 1.0),
    ("aucasaurus", "creatures/aucasaurus/lod0.glb", 1.0),
    ("aucasaurus_alpha", "creatures/aucasaurus_alpha/lod0.glb", 1.0),
    ("bauruemys", "creatures/bauruemys/lod0.glb", 1.0),
    ("campinasuchus", "creatures/campinasuchus/lod0.glb", 1.0),
    ("gasparinisaura", "creatures/gasparinisaura/lod0.glb", 1.0),
    ("jakapil", "creatures/jakapil/lod0.glb", 1.0),
    ("mussaurus", "creatures/mussaurus/lod0.glb", 1.0),
    ("secernosaurus", "creatures/secernosaurus/lod0.glb", 1.0),
    ("stegouros", "creatures/stegouros/lod0.glb", 1.0),
    ("forest_creature", "creatures/placeholder_forest_creature/lod0.glb", 1.0),
    # Starter herbivore mounts: every Evolution form is its own export at in-game size.
    ("parasaurolophus", "creatures/parasaurolophus_young/lod0.glb", 1.0),
    ("parasaurolophus-adult", "creatures/parasaurolophus_adult/lod0.glb", 1.0),
    ("parasaurolophus-alpha", "creatures/parasaurolophus_alpha/lod0.glb", 1.0),
    ("triceratops", "creatures/triceratops_young/lod0.glb", 1.0),
    ("triceratops-adult", "creatures/triceratops_adult/lod0.glb", 1.0),
    ("triceratops-alpha", "creatures/triceratops_alpha/lod0.glb", 1.0),
)
# Creature Lab expansion (ADR-0071): one export per species at in-game size.
CREATURE_EXPANSION = (
    "amargasaurus", "arctotherium", "borhyaena", "brachytrachelopan", "chilesaurus",
    "dinodontosaurus", "doedicurus", "giganotosaurus", "glyptodon", "herrerasaurus", "hippidion",
    "macrauchenia", "maip", "noasaurus", "notiomastodon", "pampaphoneus", "prestosuchus",
    "prionosuchus", "protocyon", "protypotherium", "purussaurus", "saltasaurus", "skorpiovenator",
    "smilodon_populator", "stupendemys", "talenkauen", "thylacosmilus", "tupandactylus",
    "ubirajara", "unenlagia",
)
TARGETS += tuple((key, f"creatures/{key}/lod0.glb", 1.0) for key in CREATURE_EXPANSION)

SLICE_CM = 10


def idle_action():
    actions = list(bpy.data.actions)
    exact = [a for a in actions if a.name.lower() in ("idle", "stand_idle")]
    loose = [a for a in actions if "idle" in a.name.lower()]
    return (exact or loose or actions or [None])[0]


def model_points(path, scale):
    """World-space vertices in glTF axes (x, up, forward), metres, at `scale`."""
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.ops.import_scene.gltf(filepath=str(path))
    action = idle_action()
    for obj in bpy.data.objects:
        if obj.type == "ARMATURE" and action:
            obj.animation_data_create()
            obj.animation_data.action = action
    bpy.context.scene.frame_set(0)
    graph = bpy.context.evaluated_depsgraph_get()
    points = []
    for obj in bpy.data.objects:
        # Bone display shapes are small unparented meshes; skip them.
        skinned = obj.parent is not None and obj.parent.type == "ARMATURE"
        if obj.type != "MESH" or (not skinned and len(obj.data.vertices) < 100):
            continue
        evaluated = obj.evaluated_get(graph)
        mesh = evaluated.to_mesh()
        for vertex in mesh.vertices:
            co = evaluated.matrix_world @ vertex.co
            points.append((co.x * scale, co.z * scale, -co.y * scale))
        evaluated.to_mesh_clear()
    return points


def extents(points):
    """Half-width, front and back in cm (rounded to 1 mm)."""
    cm = lambda value: round(value * 100, 1)  # noqa: E731
    return {
        "x_half_cm": cm(max((abs(p[0]) for p in points), default=0.0)),
        "front_z_cm": cm(max((p[2] for p in points), default=0.0)),
        "back_z_cm": cm(max((-p[2] for p in points), default=0.0)),
    }


def slices(points):
    """Half-width per 10 cm slice along +z, keyed by the slice's low edge in cm."""
    widths = {}
    for x, _, z in points:
        key = int((z * 100) // SLICE_CM) * SLICE_CM
        widths[key] = max(widths.get(key, 0.0), abs(x) * 100)
    return {str(key): round(widths[key], 1) for key in sorted(widths)}


def measure(path, scale):
    points = model_points(path, scale)
    low = min(p[1] for p in points)
    height = max(p[1] for p in points) - low
    torso = [p for p in points if low + 0.25 * height <= p[1] <= low + 0.80 * height]
    return {
        "scale": scale,
        "vertex_count": len(points),
        "height_cm": round(height * 100, 1),
        "full": extents(points),
        "torso_band": extents(torso),
        "slices": slices(torso),
        "full_slices": slices(points),
    }


def main():
    args = sys.argv[sys.argv.index("--") + 1 :]
    root, out = Path(args[0]), Path(args[1])
    report = {}
    for name, model, scale in TARGETS:
        if (root / model).is_file():
            report[name] = measure(root / model, scale)
            print(name, json.dumps(report[name]))
    out.write_text(json.dumps(report, indent=2) + "\n")


main()
