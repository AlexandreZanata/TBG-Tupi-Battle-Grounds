"""Render studies and a motion reel from the published titan GLBs using Blender."""

import argparse
import json
import math
import os
import sys
from pathlib import Path

import bpy
from mathutils import Vector

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from previews import creature_realism_studio as studio

ROOT = Path(__file__).resolve().parents[3]
SPECIES = {
    "brontosaurus": "ancestral_brontosaurus",
    "tyrannosaurus": "tyrannosaurus_rex",
}


def setup(res, samples):
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    studio._setup_neutral_studio(scene, samples, res)
    scene.world.node_tree.nodes["Background"].inputs["Color"].default_value = (
        0.39,
        0.42,
        0.45,
        1,
    )
    for light in [obj for obj in scene.objects if obj.type == "LIGHT"]:
        light.location *= 8
        light.data.energy *= 64
        light.data.size *= 8
    floor = bpy.data.objects["CR_Studio_Floor"]
    floor.scale = (5, 5, 1)
    bsdf = floor.data.materials[0].node_tree.nodes["Principled BSDF"]
    bsdf.inputs["Base Color"].default_value = (0.095, 0.113, 0.123, 1)
    data = bpy.data.cameras.new("Study")
    camera = bpy.data.objects.new("Study", data)
    scene.collection.objects.link(camera)
    scene.camera = camera
    return scene, camera


def load(asset, group="creatures"):
    path = ROOT / "assets" / group / asset / "lod0.glb"
    staging = ROOT / ".local/asset-factory/work" / asset / "out/lod0.glb"
    if staging.is_file() and (
        os.environ.get("TBG_TITAN_STAGING") or not path.is_file()
    ):
        path = staging
    model = studio._load_glb(path)
    studio._play(model, "Rest", 0)
    return model


def aim(camera, target, direction, width):
    studio._aim_camera(camera, target, direction, max(25, width * 2), ortho_scale=width)


def frame_model(camera, model, direction, aspect, padding=1.12):
    direction = Vector(direction).normalized()
    orientation = (-direction).to_track_quat("-Z", "Y")
    xaxis, yaxis = orientation @ Vector((1, 0, 0)), orientation @ Vector((0, 1, 0))
    deps = bpy.context.evaluated_depsgraph_get()
    points = []
    for obj in model["meshes"]:
        evaluated = obj.evaluated_get(deps)
        mesh = evaluated.to_mesh()
        points.extend([evaluated.matrix_world @ v.co for v in mesh.vertices])
        evaluated.to_mesh_clear()
    xs, ys, zs = [[p.dot(axis) for p in points] for axis in (xaxis, yaxis, direction)]
    center = (
        xaxis * ((min(xs) + max(xs)) / 2)
        + yaxis * ((min(ys) + max(ys)) / 2)
        + direction * ((min(zs) + max(zs)) / 2)
    )
    width = max(max(xs) - min(xs), (max(ys) - min(ys)) * aspect)
    aim(camera, center, direction, width * padding)


def bone(model, name, blend=0.0):
    pb = model["armature"].pose.bones[name]
    return model["armature"].matrix_world @ pb.head.lerp(pb.tail, blend)


def render(scene, path):
    path.parent.mkdir(parents=True, exist_ok=True)
    scene.render.filepath = str(path)
    bpy.ops.render.render(write_still=True)


def study(name, out, quick, views):
    scene, camera = setup((640, 420) if quick else (1024, 672), 3 if quick else 12)
    model = load(SPECIES[name])
    asset = SPECIES[name]
    bronto = name == "brontosaurus"
    for view, direction in (
        ("side", (1, 0, 0.055)),
        ("front", (0, -1, 0.11)),
        ("three-quarter", (0.78, -0.80, 0.23)),
    ):
        if view not in views:
            continue
        frame_model(
            camera,
            model,
            direction,
            scene.render.resolution_x / scene.render.resolution_y,
        )
        render(scene, out / f"{name}-{view}.png")
    head = bone(model, "head", 0.53)
    aim(camera, head, (0.89, -0.54, 0.13), 1.9 if bronto else 3.0)
    if "head" in views:
        render(scene, out / f"{name}-head.png")
    scene.render.film_transparent = True
    bpy.data.objects["CR_Studio_Floor"].hide_render = True
    scene.render.resolution_x = scene.render.resolution_y = 256
    if "icon" in views:
        render(scene, ROOT / "assets/ui/icons" / f"species_{asset}.png")
    scene.render.film_transparent = False
    bpy.data.objects["CR_Studio_Floor"].hide_render = False
    scene.render.resolution_x, scene.render.resolution_y = (
        (640, 420) if quick else (1024, 672)
    )
    for label, joint, width in (
        ("skin", "spine_02", 3.0 if bronto else 1.85),
        ("joint", "shin_l", 3.8 if bronto else 3.2),
    ):
        if label not in views:
            continue
        aim(camera, bone(model, joint, 0.4), (1, -0.13, 0.03), width)
        render(scene, out / f"{name}-{label}.png")


def lineup(out):
    scene, camera = setup((1280, 600), 12)
    animals = [
        (load(SPECIES["brontosaurus"]), 0, 0),
        (load(SPECIES["tyrannosaurus"]), 4.5, -5.5),
        (load("raptor_forest_c"), 7.6, -9.5),
        (load("relic_scout", "characters"), 8.4, -12.0),
    ]
    for model, x, y in animals:
        model["root"].location = (x, y, 0)
    bpy.context.view_layer.update()
    frame_model(
        camera,
        {"meshes": [m for model, _, _ in animals for m in model["meshes"]]},
        (1, -0.35, 0.17),
        1280 / 600,
    )
    render(scene, out / "titan-scale.png")


def variations(out):
    """Inspect the paint-only variants using the original rig, shared normals and mesh."""
    variants = json.loads((ROOT / "assets/creatures/titan_skins.json").read_text())[
        "variants"
    ]
    for species, asset in SPECIES.items():
        scene, camera = setup((560, 300), 5)
        model = load(asset)
        frame_model(camera, model, (0.84, -0.47, 0.13), 560 / 300)
        material = model["meshes"][0].data.materials[0]
        base = (
            next(n for n in material.node_tree.nodes if n.type == "BSDF_PRINCIPLED")
            .inputs["Base Color"]
            .links[0]
            .from_node
        )
        embedded = base.image
        for variant, paths in variants[asset].items():
            base.image = (
                bpy.data.images.load(str(ROOT / "assets" / paths[0]))
                if paths
                else embedded
            )
            render(scene, out / f"{species}-{variant}.png")


def movie(out, only=None, clip_filter=()):
    scene, camera = setup((640, 360), 3)
    scene.cycles.use_denoising = True
    bronto, rex = [load(asset) for asset in SPECIES.values()]
    earth = bpy.data.objects["CR_Studio_Floor"].data.materials[0]
    tree = earth.node_tree
    grain = tree.nodes.new("ShaderNodeTexNoise")
    coord = tree.nodes.new("ShaderNodeTexCoord")
    tree.links.new(coord.outputs["Object"], grain.inputs["Vector"])
    grain.inputs["Scale"].default_value = 8
    pigment = tree.nodes.new("ShaderNodeValToRGB")
    pigment.color_ramp.elements[0].color = (0.044, 0.034, 0.019, 1)
    pigment.color_ramp.elements[1].color = (0.14, 0.139, 0.066, 1)
    tree.links.new(grain.outputs["Fac"], pigment.inputs[0])
    tree.links.new(
        pigment.outputs[0], tree.nodes["Principled BSDF"].inputs["Base Color"]
    )
    blockers = []
    for asset, x, y, scale in (
        ("forest_parana_pine_a", -11, -16, 1.3),
        ("forest_tree_fern_a", -10, 3, 1.3),
        ("forest_rock_b", -5, -13, 1.7),
        ("forest_fern_a", 6, 8, 1.3),
        ("forest_shrub_a", -7, 11, 1.24),
        ("forest_tree_a", -14, 18, 1.5),
        ("forest_rock_a", -7, 4, 1.14),
    ):
        scenery = load(asset, "environment")
        scenery["root"].location = (x, y, 0)
        scenery["root"].scale = (scale,) * 3
        blockers.extend(scenery["meshes"])
    for obj in blockers:
        obj.hide_render = False
    all_clips = (
        ("Breathe", "Idle"),
        ("Walk", "Walk"),
        ("TurnLeft", "TurnRight"),
        ("Graze", "SniffGround"),
        ("HeavyStomp", "Bite"),
        ("TailSweep", "Roar"),
        ("Death", "Death"),
    )
    for take, (sa, ta) in enumerate(all_clips):
        for who, model, name in ((0, bronto, sa), (1, rex, ta)):
            if clip_filter and name not in clip_filter:
                continue
            if only and SPECIES[only] != list(SPECIES.values())[who]:
                continue
            other = [rex, bronto][who]
            for obj in other["meshes"]:
                obj.hide_render = True
            for obj in model["meshes"]:
                obj.hide_render = False
            strip = model["strips"][name]
            last = round(strip.action.frame_range[1] - strip.action.frame_range[0])
            model["root"].location = (0, 0, 0)
            model["root"].rotation_euler.z = 0
            studio._play(model, name, 0)
            frame_model(camera, model, (0.91, -0.45, 0.14), 16 / 9, padding=1.20)
            for j in range(12):
                phase = j / 11
                frame = round(last * phase)
                if take == 2:
                    model["root"].rotation_euler.z = (
                        math.radians((27, -27)[who]) * phase
                    )
                if take == 1:
                    speed = (1.4, 1.8)[who]
                    model["root"].location.y = (0.5 - phase) * speed * last / 30
                studio._play(model, name, frame)
                render(scene, out / f"{(take * 2 + who) * 12 + j:03}.png")


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("mode", choices=[*SPECIES, "scale", "movie", "variants"])
    parser.add_argument("out", type=Path)
    parser.add_argument("--quick", action="store_true")
    parser.add_argument("--only", choices=SPECIES)
    parser.add_argument("--clips", default="")
    parser.add_argument(
        "--views", default="front,three-quarter,side,skin,joint,head,icon"
    )
    args = parser.parse_args(sys.argv[sys.argv.index("--") + 1 :])
    if args.mode in SPECIES:
        study(args.mode, args.out, args.quick, args.views.split(","))
    elif args.mode == "variants":
        variations(args.out)
    elif args.mode == "scale":
        lineup(args.out)
    else:
        movie(args.out, args.only, tuple(filter(None, args.clips.split(","))))
