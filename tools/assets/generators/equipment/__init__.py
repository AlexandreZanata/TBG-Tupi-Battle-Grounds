"""Modular equipment (AF07, ART-008, MOTION01): rigid items with canonical sockets."""

from math import radians

import bmesh
import bpy

from generators import ankylosaurus_family, carnotaurus_family
from generators.sculpt import bake as baking

from . import (alpha_musket, bags, barding, barding_texture, blunderbuss, carbine, crossbow,
               crossbow_texture, firearm_texture, saddle, texture, twin_flintlock, warbow,
               warbow_texture)

SHARP_DEG = 40.0

# Weapon sockets in Blender authoring space (+Z up, front -Y, left +X),
# parented to `asset_root` with unit scale so Bevy resolves live foregrip IK
# (`socket_grip_left`) and exact projectile muzzle (`socket_projectile_origin`).
CROSSBOW_SOCKETS = {
    "socket_grip_right": (0.0, 0.0, 0.0),
    "socket_grip_left": (0.022, -0.245, -0.032),
    "socket_projectile_origin": (0.0, -0.525, 0.056),
}
BLUNDERBUSS_SOCKETS = {
    "socket_grip_right": (0.0, 0.0, 0.0),
    "socket_grip_left": (0.024, -0.195, -0.038),
    "socket_projectile_origin": (0.0, -0.502, 0.062),
}
CARBINE_SOCKETS = {
    "socket_grip_right": (0.0, 0.0, 0.0),
    "socket_grip_left": (0.022, -0.295, -0.032),
    "socket_projectile_origin": (0.0, -0.842, 0.056),
}
TWIN_FLINTLOCK_SOCKETS = {
    "socket_grip_right": (0.0, 0.0, 0.0),
    "socket_grip_left": (0.020, -0.215, -0.016),
    "socket_projectile_origin": (0.0, -0.358, 0.056),
}
WARBOW_SOCKETS = {
    "socket_grip_right": (0.0, 0.0, 0.0),
    "socket_grip_left": (0.0, -0.265, -0.008),
    "socket_projectile_origin": (0.016, -0.580, 0.022),
}
ALPHA_MUSKET_SOCKETS = {
    "socket_grip_right": (0.0, 0.0, 0.0),
    "socket_grip_left": (0.022, -0.320, -0.028),
    "socket_projectile_origin": (0.0, -1.078, 0.058),
}


def _attach_sockets(root, sockets):
    for name, loc in (sockets or {}).items():
        empty = bpy.data.objects.new(name, None)
        bpy.context.collection.objects.link(empty)
        empty.parent = root
        empty.location = loc
        empty.rotation_mode = "QUATERNION"
        empty.rotation_quaternion = (1.0, 0.0, 0.0, 0.0)
        empty.scale = (1.0, 1.0, 1.0)


def _build_rigid(mesh_fn, paint_fn, tex_size, obj_name, mesh_name, mat_name, recipe, sockets=None):
    appearance = recipe["sections"]["appearance"]
    root = bpy.data.objects.new("asset_root", None)
    bpy.context.collection.objects.link(root)
    data = mesh_fn()
    # Crisp rims on hard edges; smooth curvature elsewhere.
    sharp = [edge for edge in data.edges if edge.is_manifold and edge.calc_face_angle(0.0) > radians(SHARP_DEG)]
    bmesh.ops.split_edges(data, edges=sharp)
    mesh = bpy.data.meshes.new(mesh_name)
    data.to_mesh(mesh)
    data.free()
    for polygon in mesh.polygons:
        polygon.use_smooth = True
    obj = bpy.data.objects.new(obj_name, mesh)
    bpy.context.collection.objects.link(obj)
    obj.parent = root
    _attach_sockets(root, sockets)
    color, normal, orm = paint_fn(appearance, recipe["seed"])
    maps = {"color": baking.new_image("color", color.shape[0], "sRGB"),
            "normal": baking.new_image("normal", normal.shape[0], "Non-Color"),
            "orm": baking.new_image("orm", orm.shape[0], "Non-Color")}
    for name, array in (("color", color), ("normal", normal), ("orm", orm)):
        baking.store(maps[name], array)
    material = baking.runtime_material(maps)
    material.name = mat_name
    mesh.materials.append(material)
    baking.pack(maps)


def build_saddle(recipe):
    """The raptor saddle: one rigid mesh, one material, origin at `socket_saddle`."""
    # Leave room for the forward thigh at the peak of the run and low strike.
    fitting = {
        "width": saddle.WIDTH,
        "stirrup_x": 0.490,
        "tread_z": recipe["sections"]["fit"]["tread_z"],
        "seat_lift": 0.015,
    }

    def raptor_mesh():
        return saddle.mesh(**fitting)

    _build_rigid(raptor_mesh, texture.paint, texture.SIZE,
                 recipe["id"], "Raptor saddle", "Raptor saddle", recipe,
                 sockets=saddle.sockets(**fitting))


def build_raptor_barding(recipe):
    """ECO05 raptor bone barding: caparisons, lamellar plates and cords on the saddle's back."""
    _build_rigid(barding.mesh, barding_texture.paint, barding_texture.SIZE,
                 recipe["id"], "Raptor bone barding", "Raptor bone barding", recipe)


def build_carnotaurus_saddle(recipe):
    """Heavy Carnotaurus saddle: fitted to Carnotaurus's deep vertical chest & rider straddle."""
    fitting = {
        "width": carnotaurus_family.SADDLE_BARREL_HALF_WIDTH_M + 0.032,
        "stirrup_x": 0.560,
        "tread_z": -0.540,
        "seat_lift": 0.035,
    }

    def carno_mesh():
        return saddle.mesh(
            **fitting,
            upper=carnotaurus_family.SADDLE_BARREL_UPPER_M + 0.022,
            lower=carnotaurus_family.SADDLE_BARREL_LOWER_M,
            girth_y=carnotaurus_family.SADDLE_GIRTH_Y,
        )
    _build_rigid(carno_mesh, texture.paint, texture.SIZE,
                 "carnotaurus_saddle", "Carnotaurus saddle", "Carnotaurus saddle", recipe,
                 sockets=saddle.sockets(**fitting))


def build_ankylosaurus_saddle(recipe):
    """Armored Ankylosaurus war saddle: nestled cleanly in the contoured dorsal shell cradle."""
    width = ankylosaurus_family.SADDLE_BARREL_HALF_WIDTH_M + 0.030

    def anky_mesh():
        return saddle.mesh(
            width=width,
            upper=ankylosaurus_family.SADDLE_BARREL_UPPER_M + 0.022,
            lower=ankylosaurus_family.SADDLE_BARREL_LOWER_M,
            girth_y=ankylosaurus_family.SADDLE_GIRTH_Y,
            stirrup_x=0.515,
            tread_z=-0.520,
            seat_lift=0.060,
        )
    _build_rigid(anky_mesh, texture.paint, texture.SIZE,
                 "ankylosaurus_saddle", "Ankylosaurus saddle", "Ankylosaurus saddle", recipe,
                 sockets=saddle.sockets(width, stirrup_x=0.515, tread_z=-0.520, seat_lift=0.060))


def build_crossbow(recipe):
    """The Besta Tupi carbine-crossbow: one rigid mesh, origin at `socket_weapon_right`."""
    _build_rigid(crossbow.mesh, crossbow_texture.paint, crossbow_texture.SIZE,
                 "besta_tupi", "Besta Tupi", "Besta Tupi", recipe,
                 sockets=CROSSBOW_SOCKETS)


def build_blunderbuss(recipe):
    """Bacamarte de Silex: short flared-muzzle frontier blunderbuss at `socket_weapon_right`."""
    _build_rigid(blunderbuss.mesh, firearm_texture.paint, firearm_texture.SIZE,
                 "bacamarte_silex", "Bacamarte de Silex", "Bacamarte de Silex", recipe,
                 sockets=BLUNDERBUSS_SOCKETS)


def build_carbine(recipe):
    """Carabina de Explorador: long precision Tupi frontier carbine at `socket_weapon_right`."""
    _build_rigid(carbine.mesh, firearm_texture.paint, firearm_texture.SIZE,
                 "carabina_explorador", "Carabina de Explorador", "Carabina de Explorador", recipe,
                 sockets=CARBINE_SOCKETS)


def build_twin_flintlock(recipe):
    """Pistola de Silex Dupla: compact twin-barrel brass flintlock pistol at `socket_weapon_right`."""
    _build_rigid(twin_flintlock.mesh, firearm_texture.paint, firearm_texture.SIZE,
                 "pistola_silex_dupla", "Pistola de Silex Dupla", "Pistola de Silex Dupla", recipe,
                 sockets=TWIN_FLINTLOCK_SOCKETS)


def build_warbow(recipe):
    """Arco Longo de Ipe: tall recurved Ipe warbow with Terror Bird fletched arrow."""
    _build_rigid(warbow.mesh, warbow_texture.paint, warbow_texture.SIZE,
                 "arco_longo_ipe", "Arco Longo de Ipe", "Arco Longo de Ipe", recipe,
                 sockets=WARBOW_SOCKETS)


def build_alpha_musket(recipe):
    """Mosquete Cacador de Alfa: heavy Toxodon-bone armored sniper musket with brass sight."""
    _build_rigid(alpha_musket.mesh, firearm_texture.paint, firearm_texture.SIZE,
                 "mosquete_cacador_alfa", "Mosquete Cacador de Alfa", "Mosquete Cacador de Alfa", recipe,
                 sockets=ALPHA_MUSKET_SOCKETS)


def build_hunter_satchel(recipe):
    """Bolsa de Cacador (6 slots): rustic stitched leather satchel with brass clasps."""
    _build_rigid(bags.satchel_mesh, bags.paint, bags.TEX_SIZE,
                 "bag_hunter_satchel", "Hunter Satchel", "Hunter Satchel", recipe)


def build_explorer_pack(recipe):
    """Mochila de Explorador (12 slots): reinforced frontier pack with rolled bedroll."""
    _build_rigid(bags.explorer_pack_mesh, bags.paint, bags.TEX_SIZE,
                 "bag_explorer_pack", "Explorer Pack", "Explorer Pack", recipe)
