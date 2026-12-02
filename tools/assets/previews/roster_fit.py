"""Capture all 27 seated wardrobe, saddle and weapon combinations in the same studio."""

import sys
from pathlib import Path

import bpy
from mathutils import Matrix, Vector

sys.path.insert(0, str(Path(__file__).resolve().parent))
from mounted import _load, _play, _seat_offset, _studio
from roster import capture

MOUNTS = (("raptor_forest", "raptor_saddle", 0.015),
          ("carnotaurus_forest", "carnotaurus_saddle", 0.035),
          ("ankylosaurus_moss", "ankylosaurus_saddle", 0.060))
WEAPONS = ("besta_tupi", "bacamarte_silex", "carabina_explorador")


def attach(model, parent, socket, transform=None):
    model["root"].parent = parent["sockets"][socket]
    model["root"].matrix_parent_inverse = Matrix()
    model["root"].matrix_basis = transform if transform is not None else Matrix()


def visible(model, enabled):
    for obj in model["objects"]:
        obj.hide_render = not enabled


def main():
    assets = Path(__file__).resolve().parents[3] / "assets"
    out = Path(sys.argv[sys.argv.index("--") + 1])
    out.mkdir(parents=True, exist_ok=True)
    for species, gear, lift in MOUNTS:
        bpy.ops.wm.read_factory_settings(use_empty=True)
        scene = bpy.context.scene
        scene.render.fps = 30
        camera = _studio(scene, {"size": (400, 360), "gpu": False})
        scene.cycles.samples = 8
        mount = _load(assets / "creatures" / species / "lod0.glb")
        saddle = _load(assets / "equipment" / gear / "lod0.glb")
        attach(saddle, mount, "socket_saddle")
        _play(mount, "Idle", 10)
        for person in ("human_base", "frontier_soldier", "relic_scout"):
            rider = _load(assets / "characters" / person / "lod0.glb")
            attach(rider, mount, "socket_rider", Matrix.Translation((0, 0, lift)) @ _seat_offset(rider))
            _play(rider, "RideAim", 10)
            for item in WEAPONS:
                tool = _load(assets / "equipment" / item / "lod0.glb")
                attach(tool, rider, "socket_weapon_right")
                bpy.context.view_layer.update()
                seat = mount["sockets"]["socket_rider"].matrix_world.translation
                capture(scene, camera, seat + Vector((0, -0.10, 0.19)),
                        Vector((-0.91, -0.64, 0.30)).normalized(), 2.25,
                        out / f"{species}-{person}-{item}.png")
                visible(tool, False)
            visible(rider, False)


if __name__ == "__main__":
    main()
