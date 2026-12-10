"""Render matched titan anatomy and saddle plates in fixed world-space cameras."""

import argparse
from pathlib import Path
import sys

import bpy

sys.path.insert(0, str(Path(__file__).resolve().parent))
from creature_realism_studio import (  # noqa: E402
    _aim_camera, _apply_clay_material, _apply_wireframe_material, _load_glb, _play, _render,
    _seat_offset, _setup_neutral_studio,
)
from titan_mount_envelope import attach  # noqa: E402


FAMILIES = {
    "tyrannosaurus": {
        "body": (0.0, 0.55, 1.30), "width": 8.10,
        "head": (0.02, -2.46, 2.33), "head_width": 1.38,
        "foot": (0.16, 0.10, 0.37), "foot_width": 1.36,
        "seat": (0.0, -0.14, 2.60), "seat_width": 2.40,
        "run": ("Run", 8), "attack": ("Attack", 9), "low": ("AttackLow", 17),
        "mouth": ("Roar", 15, (0.04, -2.28, 2.43)),
        "scale": (-3.9, 6.4, (0.0, 2.50, 1.50), 14.7),
    },
    "brontosaurus": {
        "body": (0.0, 1.22, 1.93), "width": 13.55,
        "head": (0.06, -4.45, 3.24), "head_width": 1.82,
        "foot": (0.32, -1.03, 0.32), "foot_width": 1.45,
        "seat": (0.0, -0.69, 2.56), "seat_width": 2.55,
        "run": ("FastWalk", 9), "attack": ("Attack", 17), "low": ("AttackLow", 16),
        "mouth": ("Call", 35, (0.04, -3.27, 4.80)),
        "scale": (-6.2, 9.5, (0.0, 3.00, 2.00), 20.6),
    },
}
WILD = {
    "tyrannosaurus": ("tyrannosaurus_rex", 13.0 / 7.4),
    "brontosaurus": ("ancestral_brontosaurus", 30.0 / 12.6),
}
VIEWS = ("front", "profile", "rear", "three-quarter", "head", "feet", "wireframe",
         "lod1", "lod2", "walk", "run", "attack", "low-attack", "mouth", "mounted", "scale")


def mount_path(assets, key, lod):
    return assets / "creatures" / key / f"lod{lod}.glb"


def studio_camera(scene, samples, scale):
    camera = _setup_neutral_studio(scene, samples=samples, res=(640, 440))
    scene.cycles.device = "CPU"
    if scale != 1.0:
        for light in scene.objects:
            if light.type == "LIGHT":
                light.location *= scale
                light.data.energy *= scale * scale
                light.data.size *= scale
        bpy.data.objects["CR_Studio_Floor"].scale *= scale
    return camera


def make_scene(assets, mount, lod, mounted, samples, scale):
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    scene.render.fps = 30
    camera = studio_camera(scene, samples, scale)
    model = _load_glb(mount_path(assets, mount, lod))
    rider = None
    if mounted:
        saddle = _load_glb(assets / f"equipment/{mount.removesuffix('_mount')}_saddle/lod0.glb")
        rider = _load_glb(assets / "characters/human_base/lod0.glb")
        attach(saddle, model["sockets"]["socket_saddle"])
        attach(rider, model["sockets"]["socket_rider"], _seat_offset(rider))
    return scene, model, camera, rider


def plate(assets, output, family, view, samples, wild):
    plan = FAMILIES[family]
    lod = int(view[-1]) if view.startswith("lod") else 0
    asset, scale = WILD[family] if wild else (f"{family}_mount", 1.0)
    scene, model, camera, rider = make_scene(assets, asset, lod, view == "mounted", samples, scale)
    center, width = plan["body"], plan["width"]
    direction = (0.85, -0.72, 0.30)
    clip, frame = "Idle", 0
    if view in ("front", "rear"):
        center = (0.0, 0.0, plan["body"][2])
        width *= 0.54
        direction = (0.0, -1.0 if view == "front" else 1.0, 0.12)
    elif view in ("profile", "lod1", "lod2", "wireframe"):
        direction = (1.0, 0.0, 0.05)
    elif view == "head":
        center, width = plan["head"], plan["head_width"]
        direction = (0.72, -0.72, 0.23)
    elif view == "feet":
        center, width = plan["foot"], plan["foot_width"]
        direction = (0.78, -0.25, 0.18)
    elif view == "walk":
        clip, frame = "Walk", 9
        direction = (1.0, 0.0, 0.05)
    elif view == "run":
        clip, frame = plan["run"]
        direction = (1.0, 0.0, 0.10)
    elif view == "attack":
        clip, frame = plan["attack"]
        direction = (0.91, -0.40, 0.12)
    elif view == "low-attack":
        clip, frame = plan["low"]
        direction = (0.91, -0.40, 0.11)
    elif view == "mouth":
        clip, frame, center = plan["mouth"]
        width = plan["head_width"] * 1.28
        direction = (0.88, -0.40, 0.12)
    elif view == "scale":
        human_y, raptor_y, center, width = plan["scale"]
        human = _load_glb(assets / "characters/human_base/lod0.glb")
        raptor = _load_glb(assets / "creatures/raptor_forest/lod0.glb")
        human["root"].location.y += human_y
        raptor["root"].location.y += raptor_y
        _play(human, "Idle", 0)
        _play(raptor, "Idle", 0)
        direction = (1.0, 0.0, 0.06)
    elif view == "mounted":
        center, width = plan["seat"], plan["seat_width"]
        direction = (0.85, -0.42, 0.18)
    if view == "wireframe":
        _apply_wireframe_material(model["meshes"])
    _play(model, clip, frame)
    if rider:
        _play(rider, "RideIdle", frame)
    _aim_camera(camera, tuple(v * scale for v in center), direction, 30 * scale, ortho_scale=width * scale)
    _render(scene, output / f"{family}-{view}.png")


def sculpt_plates(sources, output, family, samples):
    bpy.ops.wm.open_mainfile(filepath=str(sources / family / f"{family}_highpoly.blend"))
    scene = bpy.context.scene
    plan = FAMILIES[family]
    _, scale = WILD[family]
    meshes = []
    for obj in scene.objects:
        if obj.type != "MESH":
            continue
        # The source scene also contains the game cage and redundant eye detail levels.
        visible = ("HighPoly" in obj.name or "_HP" in obj.name or obj.name.endswith("Eyes_L0"))
        obj.hide_render = not visible
        if visible:
            meshes.append(obj)
    if not meshes:
        raise ValueError(f"Missing high-poly sculpt for {family}")
    camera = studio_camera(scene, samples, scale)
    for mode, target, width, direction in (
        ("sculpt", plan["body"], plan["width"], (0.85, -0.72, 0.30)),
        ("sculpt-head", plan["head"], plan["head_width"], (0.72, -0.72, 0.23)),
        ("clay", plan["body"], plan["width"], (1.0, 0.00, 0.05)),
    ):
        if mode == "clay":
            _apply_clay_material(meshes)
        _aim_camera(camera, tuple(v * scale for v in target), direction, 30 * scale, ortho_scale=width * scale)
        _render(scene, output / f"{family}-{mode}.png")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("assets", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--samples", type=int, default=16)
    parser.add_argument("--wild", action="store_true", help="Use the full-scale wild encounter forms")
    parser.add_argument("--sculpts", type=Path, help="Render from the high-poly masters under this directory")
    parser.add_argument("--views", nargs="+", choices=VIEWS, default=VIEWS)
    args = parser.parse_args(sys.argv[sys.argv.index("--") + 1:])
    wild_views = {"front", "profile", "rear", "three-quarter", "head", "feet", "wireframe", "lod1", "lod2", "mouth"}
    for family in FAMILIES:
        if args.sculpts:
            sculpt_plates(args.sculpts.resolve(), args.output.resolve(), family, args.samples)
        else:
            for view in args.views:
                if not args.wild or view in wild_views:
                    plate(args.assets, args.output, family, view, args.samples, args.wild)


if __name__ == "__main__":
    main()
