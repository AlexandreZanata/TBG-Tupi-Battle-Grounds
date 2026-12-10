"""Blender-side entry: build one resolved recipe and export its GLB (ART-013).

Run only by the factory CLI:
blender --background --factory-startup --python blender_entry.py -- <resolved.json> <out dir>
"""

import json
import random
import sys
from pathlib import Path

import bpy

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

from exporters.gltf import export_glb  # noqa: E402
from generators import (ankylosaurus, ankylosaurus_family, blockout, capybara, capybara_family,  # noqa: E402
                        carnotaurus, carnotaurus_family, equipment, forest_kit, humanoid,
                        humanoid_family, irritator, irritator_family, megatherium, megatherium_family,
                        outpost_kit, probes, sauropod_colossal_family, terror_bird, terror_bird_family,
                        theropod, theropod_colossal_family, theropod_sr, toxodon, toxodon_family)
from generators import ancestral_gateway, biome_gateways  # noqa: E402
from generators import ancestral_arena, outlaw_kit  # noqa: E402
from generators import ambient_fauna, creature_lab, paleo, prehistoric_flora  # noqa: E402
from generators import frontier_geology  # noqa: E402
from generators.creature_realism.wildlife import pipeline as wildlife_pipeline  # noqa: E402
from generators import parasaurolophus, parasaurolophus_family, triceratops, triceratops_family  # noqa: E402
from generators import identity_family  # noqa: E402
from generators.identity import modules as identity_modules, publish as identity_publish  # noqa: E402
from generators.identity.wear import catalog as wear_catalog, module as wear_module  # noqa: E402
from generators.equipment import lightgear  # noqa: E402
from generators.explorer_city import buildings as city_buildings  # noqa: E402
from generators.creature_realism import raptor as realism_raptor  # noqa: E402
from generators.forest_kit import relics  # noqa: E402
from generators.theropod_family import PILOT_TEMPLATE, REALISM_TEMPLATE, SR_TEMPLATE  # noqa: E402


def _build_colossal_brontosaurus(recipe, out_dir=None):
    from generators.creature_realism import brontosaurus as realism_brontosaurus
    return realism_brontosaurus.build(recipe, out_dir=out_dir)


def _build_colossal_tyrannosaurus(recipe, out_dir=None):
    from generators.creature_realism import tyrannosaurus as realism_tyrannosaurus
    return realism_tyrannosaurus.build(recipe, out_dir=out_dir)

# Fixed dispatch: a recipe selects a template by name and can never name code.
BUILDERS = {
    "env_ancestral_gateway_ruin": ancestral_gateway.build,
    **{template: biome_gateways.build for template in biome_gateways.TEMPLATES},
    "env_explorer_city_v1": city_buildings.build,
    "env_strata_v1": relics.build,
    "env_roost_track_v1": relics.build,
    "env_camp_hearth_v1": relics.build,
    "env_fossil_ribs_v1": relics.build,
    "env_roost_nest_v1": relics.build,
    "blockout_biped_v1": blockout.build_biped,
    "probe_orientation_v1": probes.build_orientation_probe,
    "probe_rig_v1": probes.build_rig_probe,
    "theropod_light_v1": theropod.build,
    PILOT_TEMPLATE: theropod.build_pilot,
    SR_TEMPLATE: theropod_sr.build,
    REALISM_TEMPLATE: realism_raptor.build,
    carnotaurus_family.TEMPLATE: carnotaurus.build,
    ankylosaurus_family.TEMPLATE: ankylosaurus.build,
    terror_bird_family.TEMPLATE: terror_bird.build,
    irritator_family.TEMPLATE: irritator.build,
    megatherium_family.TEMPLATE: megatherium.build,
    capybara_family.TEMPLATE: capybara.build,
    toxodon_family.TEMPLATE: toxodon.build,
    sauropod_colossal_family.TEMPLATE: _build_colossal_brontosaurus,
    sauropod_colossal_family.MOUNT_TEMPLATE: _build_colossal_brontosaurus,
    theropod_colossal_family.TEMPLATE: _build_colossal_tyrannosaurus,
    theropod_colossal_family.MOUNT_TEMPLATE: _build_colossal_tyrannosaurus,
    "equipment_saddle_v1": equipment.build_saddle,
    "equipment_carnotaurus_saddle_v1": equipment.build_carnotaurus_saddle,
    "equipment_raptor_barding_v1": equipment.build_raptor_barding,
    "equipment_ankylosaurus_saddle_v1": equipment.build_ankylosaurus_saddle,
    "equipment_tyrannosaurus_saddle_v1": equipment.build_tyrannosaurus_saddle,
    "equipment_brontosaurus_saddle_v1": equipment.build_brontosaurus_saddle,
    "equipment_crossbow_v1": equipment.build_articulated,
    "equipment_blunderbuss_v1": equipment.build_articulated,
    "equipment_carbine_v1": equipment.build_articulated,
    "equipment_twin_flintlock_v1": equipment.build_articulated,
    "equipment_warbow_v1": equipment.build_articulated,
    "equipment_explorer_bow_v1": equipment.build_articulated,
    "equipment_alpha_musket_v1": equipment.build_articulated,
    "equipment_bag_satchel_v1": equipment.build_hunter_satchel,
    "equipment_bag_pack_v1": equipment.build_explorer_pack,
    humanoid_family.TEMPLATE: humanoid.build,
    "env_rock_v1": forest_kit.builder("rock"),
    **dict.fromkeys(lightgear.MODELS, lightgear.build),
    **{f"env_{kind}_v1": outpost_kit.builder(kind) for kind in outpost_kit.KINDS},
}
# Normal-mapped templates ship MikkTSpace tangents so the runtime matches the bake.
EXPORT_OVERRIDES = {template: {"export_tangents": True}
                    for template in (SR_TEMPLATE, REALISM_TEMPLATE, carnotaurus_family.TEMPLATE, ankylosaurus_family.TEMPLATE,
                                     sauropod_colossal_family.TEMPLATE, sauropod_colossal_family.MOUNT_TEMPLATE,
                                     theropod_colossal_family.TEMPLATE, theropod_colossal_family.MOUNT_TEMPLATE,
                                     terror_bird_family.TEMPLATE, irritator_family.TEMPLATE,
                                     megatherium_family.TEMPLATE, capybara_family.TEMPLATE, toxodon_family.TEMPLATE,
                                     "equipment_saddle_v1", "equipment_carnotaurus_saddle_v1",
                                     "equipment_raptor_barding_v1",
                                     "equipment_ankylosaurus_saddle_v1",
                                     "equipment_tyrannosaurus_saddle_v1", "equipment_brontosaurus_saddle_v1", "equipment_crossbow_v1",
                                     "equipment_blunderbuss_v1", "equipment_carbine_v1",
                                     "equipment_twin_flintlock_v1", "equipment_warbow_v1",
                                     "equipment_explorer_bow_v1",
                                     "equipment_alpha_musket_v1",
                                     "equipment_bag_satchel_v1", "equipment_bag_pack_v1",
                                     humanoid_family.TEMPLATE,
                                     "env_camp_hearth_v1", "env_roost_track_v1", "env_fossil_ribs_v1", "env_roost_nest_v1", "env_strata_v1",
                                     "env_ancestral_gateway_ruin", "env_explorer_city_v1", "env_rock_v1",
                                     *biome_gateways.TEMPLATES,
                                     *lightgear.MODELS,
                                     *(f"env_{kind}_v1" for kind in outpost_kit.KINDS))}

# ENV08-ENV12 packages register their templates here and export their own LOD chains into out_dir.
SELF_EXPORTING = {*prehistoric_flora.BUILDERS, *ambient_fauna.BUILDERS}
BUILDERS.update(prehistoric_flora.BUILDERS)
BUILDERS.update(ambient_fauna.BUILDERS)
# Seamless Frontier stage 2 biome rocks sculpt, bake and export their own LOD chain.
SELF_EXPORTING |= set(frontier_geology.BUILDERS)
BUILDERS.update(frontier_geology.BUILDERS)
# ADR-0042 Prehistoric Wildlife exports lod0-lod2 and its paint variants itself.
SELF_EXPORTING |= set(paleo.BUILDERS)
BUILDERS.update(paleo.BUILDERS)
# ADR-0071 Creature Lab expansion: thirty species through the paleo pipeline with the lab layers.
SELF_EXPORTING |= set(creature_lab.BUILDERS)
BUILDERS.update(creature_lab.BUILDERS)
# ADR-0069 Frontier Fauna Library (Creature Realism wildlife) exports its own LOD chain.
SELF_EXPORTING |= set(wildlife_pipeline.BUILDERS)
BUILDERS.update(wildlife_pipeline.BUILDERS)
# Starter herbivore mounts export their own lod0-lod2; each family's saddle is rigid equipment.
SELF_EXPORTING |= {*parasaurolophus.BUILDERS, *triceratops.BUILDERS, carnotaurus_family.TEMPLATE, ankylosaurus_family.TEMPLATE,
                   theropod_colossal_family.MOUNT_TEMPLATE, sauropod_colossal_family.MOUNT_TEMPLATE}
BUILDERS.update(parasaurolophus.BUILDERS)
BUILDERS.update(triceratops.BUILDERS)
BUILDERS[parasaurolophus_family.SADDLE_TEMPLATE] = equipment.build_parasaurolophus_saddle
BUILDERS[triceratops_family.SADDLE_TEMPLATE] = equipment.build_triceratops_saddle
EXPORT_OVERRIDES.update({template: {"export_tangents": True}
                         for template in (parasaurolophus_family.SADDLE_TEMPLATE, triceratops_family.SADDLE_TEMPLATE)})
# ADR-0047 Living Identity: the canonical exports both LODs and its sidecar files itself.
SELF_EXPORTING.add(identity_family.TEMPLATE)
BUILDERS[identity_family.TEMPLATE] = identity_publish.build
# Each hair or beard module exports both LODs fitted to the published canonical.
SELF_EXPORTING.add(identity_family.MODULE_TEMPLATE)
BUILDERS[identity_family.MODULE_TEMPLATE] = identity_modules.build
# ADR-0056 human wear modules export both LODs fitted to the published canonical (ART-017).
SELF_EXPORTING.add(wear_catalog.TEMPLATE)
BUILDERS[wear_catalog.TEMPLATE] = wear_module.build
# ENV03/ENV09 forest vegetation exports its own LOD chain with woody/canopy metadata.
SELF_EXPORTING |= set(forest_kit.LOD_BUILDERS)
BUILDERS.update(forest_kit.LOD_BUILDERS)
# Seamless Frontier stage 2 architecture kits export their own LOD chains.
SELF_EXPORTING |= set(ancestral_arena.BUILDERS) | set(outlaw_kit.BUILDERS)
BUILDERS.update(ancestral_arena.BUILDERS)
BUILDERS.update(outlaw_kit.BUILDERS)

EXPORT_OVERRIDES[humanoid_family.TEMPLATE].update(export_morph=True, export_apply=False,
                                               export_morph_normal=False, export_morph_tangent=False)


def main():
    resolved_path, out_dir = (Path(value) for value in sys.argv[sys.argv.index("--") + 1 :][:2])
    recipe = json.loads(resolved_path.read_text(encoding="ascii"))
    random.seed(recipe["seed"])
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    scene.unit_settings.system = "METRIC"
    scene.unit_settings.scale_length = 1.0
    scene.render.fps = 30
    if recipe["template"] in (sauropod_colossal_family.TEMPLATE, theropod_colossal_family.TEMPLATE) \
            or recipe["template"] in SELF_EXPORTING:
        applied = BUILDERS[recipe["template"]](recipe, out_dir=out_dir)
    else:
        BUILDERS[recipe["template"]](recipe)
        applied = export_glb(out_dir / "lod0.glb", EXPORT_OVERRIDES.get(recipe["template"]))
    city_lods = recipe["template"] == "env_explorer_city_v1"
    heritage_lods = recipe["template"] in ("env_outpost_lodge_v1", "env_outpost_stable_v1", "env_outpost_vault_v1")
    if city_lods or heritage_lods:
        builder = city_buildings.build if city_lods else outpost_kit.distant
        for lod in (1, 2):
            bpy.ops.wm.read_factory_settings(use_empty=True)
            builder(recipe, lod=lod)
            export_glb(out_dir / f"lod{lod}.glb", EXPORT_OVERRIDES[recipe["template"]])
    if recipe["template"] == "env_ancestral_gateway_ruin":
        bpy.ops.wm.read_factory_settings(use_empty=True)
        ancestral_gateway.build(recipe, distant=True)
        export_glb(out_dir / "lod1.glb", EXPORT_OVERRIDES[recipe["template"]])
    if recipe["template"] in biome_gateways.TEMPLATES:
        for lod in biome_gateways.LODS[1:]:
            bpy.ops.wm.read_factory_settings(use_empty=True)
            biome_gateways.build(recipe, lod=lod)
            export_glb(out_dir / f"lod{lod}.glb", EXPORT_OVERRIDES[recipe["template"]])
    if recipe["template"] in equipment.ARTICULATED_TEMPLATES or recipe["template"] in lightgear.MODELS:
        # The third-person LOD preserves joints and attachment markers.
        bpy.ops.wm.read_factory_settings(use_empty=True)
        BUILDERS[recipe["template"]](recipe, lod=1)
        export_glb(out_dir / "lod1.glb", EXPORT_OVERRIDES[recipe["template"]])
    result = {"blender_version": bpy.app.version_string, "export_settings": applied}
    (out_dir / "blender_result.json").write_text(json.dumps(result, sort_keys=True), encoding="ascii")


main()
