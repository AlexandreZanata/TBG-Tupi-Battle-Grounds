"""Modular equipment (AF07, ART-008): rigid items attached at a wearer's socket."""

from math import radians

import bmesh
import bpy

from generators import ankylosaurus_family, carnotaurus_family
from generators.sculpt import bake as baking

from . import blunderbuss, carbine, crossbow, crossbow_texture, firearm_texture, saddle, texture

SHARP_DEG = 40.0


def _build_rigid(mesh_fn, paint_fn, tex_size, obj_name, mesh_name, mat_name, recipe):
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
    _build_rigid(saddle.mesh, texture.paint, texture.SIZE,
                 "raptor_saddle", "Raptor saddle", "Raptor saddle", recipe)


def build_carnotaurus_saddle(recipe):
    """Heavy Carnotaurus saddle: fitted to Carnotaurus's deep vertical chest & rider straddle."""
    def carno_mesh():
        return saddle.mesh(
            width=carnotaurus_family.SADDLE_BARREL_HALF_WIDTH_M + 0.025,
            upper=carnotaurus_family.SADDLE_BARREL_UPPER_M + 0.02,
            lower=carnotaurus_family.SADDLE_BARREL_LOWER_M,
            girth_y=carnotaurus_family.SADDLE_GIRTH_Y,
        )
    _build_rigid(carno_mesh, texture.paint, texture.SIZE,
                 "carnotaurus_saddle", "Carnotaurus saddle", "Carnotaurus saddle", recipe)


def build_ankylosaurus_saddle(recipe):
    """Armored Ankylosaurus war saddle: nestled cleanly in the contoured dorsal shell cradle."""
    def anky_mesh():
        return saddle.mesh(
            width=ankylosaurus_family.SADDLE_BARREL_HALF_WIDTH_M + 0.022,
            upper=ankylosaurus_family.SADDLE_BARREL_UPPER_M + 0.02,
            lower=ankylosaurus_family.SADDLE_BARREL_LOWER_M,
            girth_y=ankylosaurus_family.SADDLE_GIRTH_Y,
        )
    _build_rigid(anky_mesh, texture.paint, texture.SIZE,
                 "ankylosaurus_saddle", "Ankylosaurus saddle", "Ankylosaurus saddle", recipe)


def build_crossbow(recipe):
    """The Besta Tupi carbine-crossbow: one rigid mesh, origin at `socket_weapon_right`."""
    _build_rigid(crossbow.mesh, crossbow_texture.paint, crossbow_texture.SIZE,
                 "besta_tupi", "Besta Tupi", "Besta Tupi", recipe)


def build_blunderbuss(recipe):
    """Bacamarte de Silex: short flared-muzzle frontier blunderbuss at `socket_weapon_right`."""
    _build_rigid(blunderbuss.mesh, firearm_texture.paint, firearm_texture.SIZE,
                 "bacamarte_silex", "Bacamarte de Silex", "Bacamarte de Silex", recipe)


def build_carbine(recipe):
    """Carabina de Explorador: long precision Tupi frontier carbine at `socket_weapon_right`."""
    _build_rigid(carbine.mesh, firearm_texture.paint, firearm_texture.SIZE,
                 "carabina_explorador", "Carabina de Explorador", "Carabina de Explorador", recipe)
