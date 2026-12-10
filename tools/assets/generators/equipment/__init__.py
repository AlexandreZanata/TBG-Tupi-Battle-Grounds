"""Modular equipment (AF07, ART-008, MOTION01): rigid items with canonical sockets."""

from math import radians

import bmesh
import bpy

from generators import ankylosaurus_family, carnotaurus_family, herbivore_mount_family
from generators import parasaurolophus_family, sauropod_colossal_family, theropod_colossal_family, triceratops_family
from generators.sculpt import bake as baking

from . import (alpha_musket, bags, barding, barding_texture, blunderbuss, carbine, crossbow, explorer_bow, saddle,
               texture, twin_flintlock, warbow, weapon_assembly)

# ART-015: weapons rebuilt as articulated assets with a first-person lod0 and a lod1.
ARTICULATED = {
    "equipment_explorer_bow_v1": explorer_bow,
    "equipment_alpha_musket_v1": alpha_musket,
    "equipment_twin_flintlock_v1": twin_flintlock,
    "equipment_carbine_v1": carbine,
    "equipment_blunderbuss_v1": blunderbuss,
    "equipment_crossbow_v1": crossbow,
    "equipment_warbow_v1": warbow,
}
ARTICULATED_TEMPLATES = set(ARTICULATED)

SHARP_DEG = 40.0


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


def _build_mount_saddle(recipe, family, label):
    """A starter herbivore saddle fitted to the measured back of the form `fit.stage` selects."""
    fit = family.SADDLE[herbivore_mount_family.stage(recipe)]
    # The same clearance over the rest barrel as the Ankylosaurus saddle: dorsal flexion and
    # the rider's thighs must not push the blanket into the hide.
    fitting = {"width": fit["half_width"] + 0.030, "stirrup_x": fit["stirrup_x"], "tread_z": fit["tread_z"],
               "seat_lift": fit["seat_lift"]}

    def fitted_mesh():
        return saddle.mesh(**fitting, upper=fit["upper"] + 0.022, lower=fit["lower"], girth_y=fit["girth_y"])

    _build_rigid(fitted_mesh, texture.paint, texture.SIZE, recipe["id"], label, label, recipe,
                 sockets=saddle.sockets(**fitting))


def build_parasaurolophus_saddle(recipe):
    """Parasaurolophus saddle: shaped to the young, adult or alpha hadrosaur back."""
    _build_mount_saddle(recipe, parasaurolophus_family, "Parasaurolophus saddle")


def build_triceratops_saddle(recipe):
    """Triceratops saddle: a broad seat over the ceratopsian withers, behind the frill."""
    _build_mount_saddle(recipe, triceratops_family, "Triceratops saddle")


def build_tyrannosaurus_saddle(recipe):
    """Heavy American Old West apex saddle fitted to the 7.40 m Tyrannosaurus mount back."""
    fitting = {
        "width": theropod_colossal_family.SADDLE_BARREL_HALF_WIDTH_M + 0.032,
        "stirrup_x": 0.610,
        "tread_z": -0.500,
        "seat_lift": 0.040,
    }

    def rex_mesh():
        return saddle.mesh(
            **fitting,
            upper=theropod_colossal_family.SADDLE_BARREL_UPPER_M + 0.022,
            lower=theropod_colossal_family.SADDLE_BARREL_LOWER_M,
            girth_y=theropod_colossal_family.SADDLE_GIRTH_Y,
        )

    _build_rigid(rex_mesh, texture.paint, texture.SIZE,
                 "tyrannosaurus_saddle", "Tyrannosaurus saddle", "Tyrannosaurus saddle", recipe,
                 sockets=saddle.sockets(**fitting))


def build_brontosaurus_saddle(recipe):
    """Grand American Old West frontier saddle fitted to the broad 12.60 m Brontosaurus back."""
    fitting = {
        "width": sauropod_colossal_family.SADDLE_BARREL_HALF_WIDTH_M + 0.035,
        # At the raised tread the flank narrows above the widest barrel.
        # Keep the ankle reachable without pulling the blanket off the withers.
        "stirrup_x": 0.690,
        "stirrup_flank_width": 0.620,
        "tread_z": -0.370,
        "seat_lift": 0.055,
    }

    def bronto_mesh():
        return saddle.mesh(
            **fitting,
            upper=sauropod_colossal_family.SADDLE_BARREL_UPPER_M + 0.022,
            lower=sauropod_colossal_family.SADDLE_BARREL_LOWER_M,
            girth_y=sauropod_colossal_family.SADDLE_GIRTH_Y,
        )

    _build_rigid(bronto_mesh, texture.paint, texture.SIZE,
                 "brontosaurus_saddle", "Brontosaurus saddle", "Brontosaurus saddle", recipe,
                 sockets=saddle.sockets(**fitting))


def build_articulated(recipe, lod=0):
    """An ART-015 weapon: skinned to its joints, palm and reload sockets, one LOD per call."""
    weapon_assembly.build(ARTICULATED[recipe["template"]], recipe, lod)


def build_hunter_satchel(recipe):
    """Bolsa de Cacador (6 slots): rustic stitched leather satchel with brass clasps."""
    _build_rigid(bags.satchel_mesh, bags.paint, bags.TEX_SIZE,
                 "bag_hunter_satchel", "Hunter Satchel", "Hunter Satchel", recipe)


def build_explorer_pack(recipe):
    """Mochila de Explorador (12 slots): reinforced frontier pack with rolled bedroll."""
    _build_rigid(bags.explorer_pack_mesh, bags.paint, bags.TEX_SIZE,
                 "bag_explorer_pack", "Explorer Pack", "Explorer Pack", recipe)
