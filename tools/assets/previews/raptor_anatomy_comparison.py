"""Render matched Blender plates of experimental and published Raptor models."""

import argparse
import sys
from pathlib import Path

import bpy

sys.path.insert(0, str(Path(__file__).resolve().parent))
from creature_realism_studio import (  # noqa: E402
    _aim_camera,
    _apply_clay_material,
    _load_glb,
    _play,
    _render,
    _setup_neutral_studio,
)


# Lock cameras in rig space so anatomy changes cannot reframe the comparison.
VIEWS = {
    "threequarter": ((0.0, 0.45, 0.92), (0.86, -0.88, 0.25), 3.75),
    "profile": ((0.0, 0.54, 0.90), (1.0, 0.0, 0.045), 4.45),
    "skull": ((0.035, -1.035, 1.62), (0.86, -0.52, 0.12), 0.80),
    "skin": ((0.19, -0.13, 1.16), (0.97, -0.22, 0.18), 0.48),
}
COMPARISON = ("threequarter", "profile", "skull")


def main():
    argv = sys.argv[sys.argv.index("--") + 1 :] if "--" in sys.argv else []
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("model", type=Path, help="Raptor GLB or Blender sculpt to render")
    parser.add_argument("out", type=Path, help="Directory for the PNG plates")
    parser.add_argument("--samples", type=int, default=16)
    parser.add_argument("--threads", type=int, default=4)
    parser.add_argument("--views", nargs="+", choices=VIEWS, default=COMPARISON)
    parser.add_argument(
        "--shaded", action="store_true", help="Render authored materials from a Blender sculpt"
    )
    args = parser.parse_args(argv)

    model = args.model.resolve()
    is_sculpt = model.suffix == ".blend"
    if is_sculpt:
        bpy.ops.wm.open_mainfile(filepath=str(model))
        if not args.shaded:
            meshes = [
                obj for obj in bpy.context.scene.objects
                if obj.type == "MESH" and not obj.hide_render
            ]
            _apply_clay_material(meshes)
    else:
        bpy.ops.wm.read_factory_settings(use_empty=True)

    scene = bpy.context.scene
    camera = _setup_neutral_studio(scene, samples=args.samples, res=(960, 640))
    bpy.data.objects["CR_Studio_Floor"].scale *= 4.0
    scene.cycles.device = "CPU"
    scene.render.threads_mode = "FIXED"
    scene.render.threads = args.threads
    if not is_sculpt:
        _play(_load_glb(model), "Rest", 0)

    for name in args.views:
        target, direction, width = VIEWS[name]
        # The profile camera stays above the floor across the full ortho frame.
        _aim_camera(camera, target, direction, 15.0, ortho_scale=width)
        _render(scene, args.out.resolve() / f"{name}.png")


if __name__ == "__main__":
    main()
