"""Assemble each building from its workshop and publish its three authored detail levels."""

from math import radians

import bmesh
import bpy

from . import commerce, crafts, gathering, industry, landmarks, surfaces
from .catalog import BUILDINGS, EXTRAS
from .joinery import Workshop

MODELS = {
    "resource_market": commerce.market,
    "weapon_workshop": crafts.workshop,
    "frontier_forge": crafts.forge,
    "mount_artisan": crafts.artisan,
    "clan_hall": gathering.hall,
    "expedition_center": gathering.expedition,
    "player_market": commerce.player_market,
    "training_ground": landmarks.training,
    "ancestral_museum": landmarks.museum,
    "explorer_tavern": gathering.tavern,
    "world_event_center": landmarks.ceremony,
    "frontier_apothecary": commerce.apothecary,
    "resource_farm": commerce.farm,
    "plaza_beacon": landmarks.beacon,
    "plaza_bench": landmarks.bench,
    "plaza_planter": landmarks.planter,
    "forest_sawmill": industry.forest_sawmill,
    "basalt_quarry": industry.basalt_quarry,
    "highland_mine": industry.highland_mine,
    "frontier_tannery": industry.frontier_tannery,
    "fiber_workshop": industry.fiber_workshop,
}


def build(recipe, lod=0):
    params = recipe["sections"]["shape"]
    kind = (BUILDINGS + EXTRAS)[int(params["design"])]
    shop = Workshop(recipe["seed"], lod)
    MODELS[kind](shop)
    data = shop.finish()
    sharp = [edge for edge in data.edges if edge.is_manifold and edge.calc_face_angle(0.0) > radians(47)]
    bmesh.ops.split_edges(data, edges=sharp)
    mesh = bpy.data.meshes.new(kind.replace("_", " ").title())
    data.to_mesh(mesh)
    data.free()
    for poly in mesh.polygons:
        poly.use_smooth = True
    mesh.materials.append(surfaces.material(params, (1024, 512, 256)[lod]))
    root = bpy.data.objects.new("asset_root", None)
    bpy.context.collection.objects.link(root)
    obj = bpy.data.objects.new(kind, mesh)
    bpy.context.collection.objects.link(obj)
    obj.parent = root
    return obj
