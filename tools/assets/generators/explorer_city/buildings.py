"""Assemble each building from its workshop and publish its three authored detail levels."""

from math import radians

import bmesh
import bpy

from . import (
    armoury,
    commerce,
    crafts,
    gateways,
    gathering,
    industry,
    landmarks,
    ranch,
    ranch_hall,
    ranch_pens,
    ranch_yards,
    road_gates,
    signs,
    surfaces,
    tailoring,
    titan_pens,
)
from .catalog import DESIGNS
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
    "ranch_gate": ranch.ranch_gate,
    "ranch_palisade": ranch.ranch_palisade,
    "grand_ranch_hall": ranch_hall.grand_ranch_hall,
    "ranch_pen_raptor": ranch_pens.ranch_pen_raptor,
    "ranch_pen_carnotaurus": ranch_pens.ranch_pen_carnotaurus,
    "ranch_pen_ankylosaurus": ranch_pens.ranch_pen_ankylosaurus,
    "ranch_pen_parasaurolophus": ranch_pens.ranch_pen_parasaurolophus,
    "ranch_pen_triceratops": ranch_pens.ranch_pen_triceratops,
    "ranch_nursery": ranch_yards.ranch_nursery,
    "ranch_recovery": ranch_yards.ranch_recovery,
    "ranch_training_ring": ranch_yards.ranch_training_ring,
    "ranch_plaque": ranch.ranch_plaque,
    "ranch_pen_tyrannosaurus": titan_pens.ranch_pen_tyrannosaurus,
    "ranch_pen_brontosaurus": titan_pens.ranch_pen_brontosaurus,
    "explorer_outfitter": tailoring.outfitter,
    "ancestral_armory": armoury.armory,
    "sign_market": signs.sign_market,
    "sign_ranch": signs.sign_ranch,
    "sign_forge": signs.sign_forge,
    "sign_farm": signs.sign_farm,
    "sign_plaza": signs.sign_plaza,
    "sign_beginners": signs.sign_beginners,
    "gateway_scorched_obsidian": gateways.gateway_scorched_obsidian,
    "gateway_sand_sandstone": gateways.gateway_sand_sandstone,
    "gateway_frozen_glacier": gateways.gateway_frozen_glacier,
    "explorer_road_gate_east": road_gates.east,
    "explorer_road_gate_west": road_gates.west,
}


def build(recipe, lod=0):
    params = recipe["sections"]["shape"]
    kind = DESIGNS[int(params["design"])]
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
