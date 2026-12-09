# ADR-0069: Frontier Fauna Library for the Far Biomes

- **Status:** Proposed (all stats, levels, loot chances, spawn cadence and body capsules are proposed until measured and reviewed)
- **Date:** 2026-12-09
- **Stage:** Seamless Frontier stage 2, stream C
- **Catalog revision:** set at integration (`31`); the stream branch keeps `30`
- **Wire protocol:** unchanged; released forms append after the bandits from ordinal `53` (none while all are held)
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
   `crates/tbg-world-core/tests/adr0069_frontier_fauna_contract.rs`. Each species
   ships only with its model (decision 8).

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

4. **Nine once-only Chronicles side quests** (source
   `tools/world/frontier_fauna_quests.json`, written to
   `content/backend/quests/side_seamless_fauna.json`) cover discovery,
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

8. **Hold until the model ships (coordinator decision, 2026-12-09).** A species
   ships only when every one of its forms has a published model in
   `assets/registry.json` that binds its content id. No stand-in visuals and no
   placeholder boxes. Until then the species is *held*, and
   `generate_frontier_fauna.py` writes none of its content: no species row,
   territory, spawn pad, map place, genetics, body, ground-loot chance, backend
   creature row or loot table. It also leaves out the side quests that need the
   species, or that need a held quest. The release units are `RELEASE_UNITS`;
   the woolly mammoth ships together with its alpha. Everything stays parked in
   the generator, in `tools/world/frontier_fauna_quests.json` and in
   `frontier_fauna_family.PARKED_RECIPES`. The core contract test reads the
   registry and asserts that held forms appear nowhere and that released forms
   take ordinals from 53.

## Status at handoff (2026-12-09)

**Shipping now:** the three ambient animals, the roadside herds of existing
species in trail forests 1–5 (with their genetics levels), and one side quest,
`side_fauna_roadside_herds`. That quest uses no new loot table or item. Audio
banks and i18n names for the held species are harmless and ship too.

**Held:** all six release units (protoceratops, oviraptor, woolly mammoth with
its alpha, woolly rhino, dire wolf, megalania), because none has a published
model. Eight side quests are held with them. On a replay that holds every unit,
the four far-biome region files and the bodies, ground-loot, backend-creature
and loot-table files are byte-identical to the pre-ADR-0069 base. A simulated
replay with every model published reproduces the full content of `51840651`
byte for byte.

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
registered assets (BE001-I02). Because held species have no backend row, every
shipped row names the species' own published model.

**Releasing a species.** For each unit:

1. Build its models until they pass the Stage 10 gates and visual review.
2. Write `asset_source/creatures/<id>.json` from `parked_recipe(key)` and
   publish with `cli.py build <id>`. The alpha mammoth needs its own model.
3. Replay `python3 tools/world/generate_frontier_fauna.py`. Then refresh the
   catalog and backend manifest hashes and regenerate the Chronicles catalog
   report (`scripts/chronicles-catalog-report.py`).
4. Bump the catalog revision for the release that ships it.
5. Wire the client presentation (see "Deferred").

Release units in `FRONTIER_FAUNA_ORDER` order. A unit released out of order
takes the next ordinal, and a later, earlier-listed unit would then move it.
Once a form has shipped, reorder `FRONTIER_FAUNA_ORDER` so that its ordinal
never moves (C007). Released quests stay within the Chronicles bounds
(+8 side quests at most).

## Deferred

- **Creature Realism models and release of the six held units.** See "Status at handoff".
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

- The roads of trail forests 1–5 gain visible but non-hostile herds now. The far
  biomes gain level 18–28 hunting content as each held unit is released.
- `content/regions/*.json`, `content/catalog.json` and
  `content/backend/manifest.json` are conflict-prone at integration; replay the
  generator and refresh hashes instead of hand-merging.
- The public definition count stays at 52 while every unit is held. It grows to
  at most 59 as units are released, without a wire version change.
