"""Inspect authored ranged-equipment sockets and transport on each humanoid and mount in Blender."""

import argparse
import json
from pathlib import Path
import sys

import bpy
from mathutils import Matrix, Vector, Quaternion

sys.path.insert(0, str(Path(__file__).resolve().parent))
from mounted import _load, _play, _seat_offset, _studio
from roster import capture
from roster_fit import MOUNTS, attach, visible

PEOPLE = ("human_base", "frontier_soldier", "relic_scout")
WEAPONS = ("pistola_silex_dupla", "arco_longo_ipe", "mosquete_cacador_alfa")
# Presentation transforms of the weapon relative to the back socket, in glTF axes.
SLINGS = (
    ((-.17, -.14, -.01), (.48, .88, 0), 0),
    ((-.20, -.08, -.10), (.80, .10, 0), .70),
    ((-.20, -.32, -.08), (.54, .84, .02), 0),
)


def transport_pose(index, person):
    offset, direction, roll = SLINGS[index]
    delta = Vector(offset) - Vector((0, 0, .18 if person == "frontier_soldier" else .085))
    axis = Vector((0, 0, 1))
    orientation = axis.rotation_difference(Vector(direction).normalized()) @ Quaternion(axis, roll)
    # Blender's importer maps glTF +Y up, +Z forward to Blender +Z up, -Y forward.
    to_blender = Matrix.Rotation(1.5707963267948966, 4, "X")
    return to_blender @ Matrix.LocRotScale(delta, orientation, None) @ to_blender.inverted()


def views(foot):
    if foot:
        return (("Aim", 7), ("Shoot", 3), ("Reload", 12))
    return (("RideAim", 7), ("RideShoot", 3), ("RideReload", 12), ("Mount", 9), ("Dismount", 10))


def series(assets, characters, output, person, species, gear, lift):
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    camera = _studio(scene, {"size": (400, 360), "gpu": False})
    scene.cycles.samples = 4
    scene.render.fps = 30
    rider = _load(characters / person / "lod0.glb")
    foot = species == "foot"
    if not foot:
        mount = _load(assets / "creatures" / species / "lod0.glb")
        saddle = _load(assets / "equipment" / gear / "lod0.glb")
        attach(saddle, mount, "socket_saddle")
        attach(rider, mount, "socket_rider", Matrix.Translation((0, 0, lift)) @ _seat_offset(rider))
        _play(mount, "Idle", 6)
    result = {}
    for index, item in enumerate(WEAPONS):
        weapon = _load(assets / "equipment" / item / "lod0.glb")
        for pose, frame in views(foot):
            _play(rider, pose, frame)
            stowed = pose in ("Mount", "Dismount")
            socket = "socket_back" if stowed else "socket_weapon_right"
            attach(weapon, rider, socket, transport_pose(index, person) if stowed else None)
            bpy.context.view_layer.update()
            source = rider["sockets"][socket].matrix_world
            right, left, tip = (weapon["sockets"]["socket_" + key].matrix_world.translation
                                for key in ("grip_right", "grip_left", "projectile_origin"))
            if not stowed and (source.translation - right).length > .005:
                raise ValueError(f"{person} {pose} {item}: authored primary grip exceeds 5 mm")
            name = f"{species}-{person}-{item}-{pose}"
            result[name] = {"socket": socket, "muzzle_to_main_grip_m": round((tip-right).length, 4),
                            "grip_separation_m": round((left-right).length, 4),
                            "authored_primary_offset_m": round((right-source.translation).length, 4)}
            view = (.68, .96, .25) if stowed else (-.78, -.99, .27)
            seat = rider["sockets"]["socket_seat"].matrix_world.translation
            target = seat + Vector((0, -.08, .30))
            capture(scene, camera, target, Vector(view).normalized(), 1.95 if foot else 2.55,
                    output / f"{name}.png")
        visible(weapon, False)
    (output / f"{species}-{person}.json").write_text(json.dumps(result, indent=2) + "\n")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--assets", required=True, type=Path)
    parser.add_argument("--characters", required=True, type=Path)
    parser.add_argument("--output", required=True, type=Path)
    parser.add_argument("--people", choices=PEOPLE, nargs="+", default=PEOPLE)
    args = parser.parse_args(sys.argv[sys.argv.index("--") + 1:])
    args.output.mkdir(parents=True, exist_ok=True)
    for person in args.people:
        for species, gear, lift in (("foot", None, 0.), *MOUNTS):
            series(args.assets, args.characters, args.output, person, species, gear, lift)
