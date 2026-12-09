# ADR-0069: Frontier Fauna Library for the Far Biomes

- **Status:** Proposed (all stats, levels, loot chances, spawn cadence and body capsules are proposed until measured and reviewed)
- **Date:** 2026-12-09
- **Stage:** Seamless Frontier stage 2, stream C
- **Catalog revision:** set at integration (`31`); the stream branch keeps `30`
- **Wire protocol:** unchanged; seven public ordinals append after the bandits at `53..=59`
- **Contracts:** `C005` (content catalog), `C007` (stable wire ordinals), `C012` (authoritative combat and aggression), asset contracts in `docs/assets/CONTRACTS.md`
- **Plan:** [SEAMLESS-FAUNA.md](../fauna/SEAMLESS-FAUNA.md)

## Context

The far biomes added by ADR-0065 (Sand Desert, Frozen Desert, Scorched Lands) and
Bandit City (ADR-0066) reuse forest species or have no wildlife at all. Travel
between maps passes empty roads. The owner asked on 2026-12-08 for a creature
library for those biomes, roadside fauna that makes travel interesting, and
hunting quests for the new biomes.

## Decision

1. **Seven authoritative species** (server-owned position, combat, XP and loot):

   | Content id | Region · habitat | Levels | Temperament | Role |
   |---|---|---|---|---|
   | `protoceratops` | Sand Desert · Dune Flats | 18–21 | defensive herd of 4 | roadside herd |
   | `oviraptor` | Sand Desert · Oasis Nesting Ground | 19–22 | defensive trio | off-road nest |
   | `woolly-mammoth` | Frozen Desert · Mammoth Steppe | 23–26 | defensive herd of 3 | roadside herd |
   | `woolly-mammoth-alpha` | Mammoth Steppe, `elite_every_spawns: 9` (every 10th spawn) | 26–28 | territorial herd bull, mini boss | elite |
   | `woolly-rhino` | Frozen Desert · Frost Moraine | 24–27 | territorial, solitary or pair | off-road predator |
   | `dire-wolf` | Frozen Desert · Wolf Hollow | 22–25 | territorial pack of 3 | off-road predator |
   | `megalania` | Scorched Lands · Basalt Ledges; Bandit City · Outskirt Rocks | 21–25 | territorial ambusher | off-road predator |

   The public ordinal order is fixed in `FRONTIER_FAUNA_ORDER`
   (`crates/tbg-world-core/src/content/mod.rs`) and asserted by
   `crates/tbg-world-core/tests/adr0069_frontier_fauna_contract.rs`.

2. **Roadside placement.** Grazing herds sit 18–30 m beside the client worn
   trails with alarm radii below that offset, so passing riders see them without
   starting a fight. Predators sit at least 35 m from any route with aggro radii
   of at most 11 m. Trail forests 1–5 gain roadside herds of existing passive
   and defensive species; no new predator is placed on a road.
   `tools/world/worn_trails.py` ports the client trail routing for this check.

3. **Economy uses existing resources only.** No new item, currency or sink.
   Loot tables `protoceratops_common`, `oviraptor_common`,
   `woolly_mammoth_spoils`, `woolly_mammoth_alpha_spoils`,
   `woolly_rhino_spoils`, `dire_wolf_common` and `megalania_spoils` draw from
   `dinosaur_hide`, `osteoderm_fragment`, `animal_bone`, `theropod_feather`,
   `shell_fragment`, `megatherium_hide`, `rare_fossil`, `predator_tooth` and
   `capybara_pelt`. Ground-loot chances: 40, 40, 50, 85, 55, 45 and 55 percent.

4. **Nine once-only Chronicles side quests**
   (`content/backend/quests/side_seamless_fauna.json`) cover discovery,
   reconnaissance and hunting in the new habitats and the roadside herds.

5. **Three client-only ambient animals** (`fauna_gobekko_a`,
   `fauna_dicrostonyx_a`, `fauna_argentavis_a`) bring life to the far biomes.
   They are decorative: no XP, loot, collision or combat.

6. **One writer for region content.** `tools/world/generate_frontier_fauna.py`
   is the only writer of the new species, territories, fauna spawn pads and map
   places in region files. It is idempotent and must be replayed after merges
   that touch region files, followed by the catalog and backend manifest hash
   refresh.

7. **Asset method.** The seven species are produced through the Asset Factory
   with a parametric Creature Realism generator
   (`tools/assets/generators/creature_realism/wildlife/`, family table
   `frontier_fauna_family.py`): the Raptor and Herbivore Creature Realism
   method (closed quad-flow cage, Catmull-Clark sculpt, 3D eyes, zone shading,
   2048 px bake, semantic weights) generalised to ceratopsian, proboscidean,
   rhinocerotid, canid, varanid and feathered-biped body plans. Rigs and clips
   reuse the Prehistoric Wildlife rig contract (`paleo_family.parents`) and its
   planted-foot clip library.

## Status at handoff (2026-12-09)

Delivered and verified on `seamless/fauna`: content, genetics, backend
creatures, loot and ground loot, body capsules, quests, i18n, ambient animals
with assets and evidence, and the audio banks.

**Creature Realism assets: set aside (not published).** The generic generator,
the family table and the factory registration are committed as work in progress;
no species is in `assets/registry.json`. The furthest species, `protoceratops`,
completed one full build (cage, sculpt, bake, rig, clips, LOD0–LOD2 in about
3 minutes) and was rejected on review
([WIP evidence](../evidence/media/origins-seamless-fauna/protoceratops_wip_rejected.jpg)):

- the frill is a thin vertical blade with a stretched texture instead of a sloped
  shield, and the beak is oversized;
- the limb roots leave deep dents at the shoulder and the hip;
- the Stage 10 audit fails every clip on edge stretch (123x to 1810x, so some
  vertices follow the wrong bone), `Feed` sinks 5 cm below the ground, and
  47 % of the accessory UV faces are collapsed;
- LOD0 failed `mesh.non_manifold`: both faces of the thin frill projected onto
  one surface point. `pipeline._separate_collapsed` now moves such vertices
  back toward the cage; that fix is not yet verified by a rebuild.

The other six species never completed a build. Their recipe parameters (seeds
6901–6907, definitions, appearance overrides) are parked in
`frontier_fauna_family.PARKED_RECIPES`, and `parked_recipe(key)` writes the
`asset_source/creatures/<id>.json` document once a species passes review. This keeps
`cli.py build --changed` from publishing an unreviewed species.

**Backend binding.** `content/backend/creatures/creatures.json` must name
registered assets (BE001-I02). Until a species is published,
`generate_frontier_fauna.py` binds its backend row to the closest registered
stand-in (`STAND_INS`: triceratops_young, buitreraptor, megatherium,
megatherium_alpha, toxodon, raptor_agile, campinasuchus), as the bandit rows do.
Replaying the generator after publication binds the species' own asset. The
client does not read this field.

**Release gate.** The client draws a definition from the registry's bindings.
Without a published asset, each of the seven species is drawn as the built-in
magenta placeholder box. The owner must choose one of three options before the
species ship: hold their spawn pads and the hunting quests, approve client
stand-in visuals, or wait for the Creature Realism assets.

## Deferred

- **Creature Realism assets for the seven species.** See "Status at handoff".
  Next steps: frill as a sloped shield, beak proportions, limb-root blending,
  weight audit (`wildlife/verify.py` stretch gate), accessory unwrap. Then build,
  audit and review species by species, write each recipe from
  `parked_recipe(key)`, and publish through `cli.py build <id>`.
- **Client presentation wiring** once each asset is published:
  `wildlife_size()` in `crates/tbg-world-client/src/game/roster/mesh_lod.rs`,
  the rig map in `assets/presentation/living.json`, radar icons in
  `crates/tbg-world-client/src/game/autofarm/radar.rs` and
  `tools/assets/previews/render_icons.py`, and the 16-view evidence sheets.
- **Body capsules and footprints** in `generate_frontier_fauna.py`
  (`TODO(p06 ...)`) are proposed from the plan's body lengths. Refit them with
  `tools/assets/previews/fit_body_capsules.py` after each asset is registered.
- **Next species** (planned, not built): `psittacosaurus`, `noasaurus`,
  `smilodon`.
- **Balance.** HP, XP, damage, spawn cadence and loot chances need a measured
  playtest at levels 18–28.

## Consequences

- The far biomes gain level 18–28 hunting content, and the roads gain visible
  but non-hostile herds.
- `content/regions/*.json`, `content/catalog.json` and
  `content/backend/manifest.json` are conflict-prone at integration; replay the
  generator and refresh hashes instead of hand-merging.
- The public definition count grows from 52 to 59 without a wire version change.
