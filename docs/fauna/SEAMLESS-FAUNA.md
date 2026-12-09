# Seamless Frontier fauna library (stage 2, stream C)

Owner request of 2026-12-08: a new creature library for the far biomes, roadside
fauna that makes travel between maps interesting, and hunting quests for the new
biomes. Decision record: [ADR-0069](../decisions/ADR-0069-frontier-fauna-library.md).
All numbers are **proposed** until measured and reviewed.

## Audit of the catalogue before this stage

| Biome | Authoritative residents on `main` (0.9.4.2) | Gap |
|---|---|---|
| Sand Desert (12) | terror-bird, stegouros, aucasaurus, bandit-pillager | No desert-adapted herbivore or small desert animal; every hunt is a forest species moved to sand. |
| Frozen Desert (13) | megatherium, toxodon, tyrannosaurus-rex, bandit-marauder | Warm-climate mammals only; no cold-adapted herd, predator or small mammal. |
| Scorched Lands (11) | aucasaurus, megatherium, tyrannosaurus-rex | No rock-adapted animal; three species shared with other regions. |
| Bandit City (14) | bandit raider/pillager/marauder | No wildlife at all on the rocky outskirts. |
| Trail forests 1–5 | existing forest species | Fauna sits in two or three dens per trail; nothing along the road itself. |

Client ambient life (`game/ambient_life/`) covers forest birds, a lizard, a frog,
a mammal and a dragonfly, all bound to forest microhabitats. The far biomes have
no ambient animal.

Not duplicated: small ornithopods (gasparinisaura), feathered dromaeosaurs
(buitreraptor, austroraptor), abelisaurids (aucasaurus), armored ankylosaurs
(stegouros), giant ground sloths (megatherium), notoungulates (toxodon), ground
birds (terror-bird), crocodyliforms (campinasuchus, irritator).

## Species plan

Class: **H** huntable (authoritative), **P** predator (authoritative), **A**
ambient (client-only, decorative, never gives XP, loot or combat).

| # | Id (content / asset) | Class | Biome · habitat | Levels | Temperament and behaviour | Plan |
|---|---|---|---|---|---|---|
| 1 | `protoceratops` / `protoceratops` | H | Sand Desert · Dune Flats (roadside herd) | 18–21 | Defensive herd of 4: grazes beside the road, alerts and defends kin, beak-and-frill butt | Quadruped ceratopsian, scales |
| 2 | `oviraptor` / `oviraptor` | H | Sand Desert · Oasis Nesting Ground | 19–22 | Defensive trio guarding a nest: alerts the group, pecks and kicks, does not chase far | Feathered biped |
| 3 | `woolly-mammoth` / `woolly_mammoth` | H | Frozen Desert · Mammoth Steppe (roadside herd) | 23–26 | Defensive herd of 3: grazes, trumpets an alarm, the herd defends kin with tusk sweeps | Quadruped proboscidean, long fur |
| 3a | `woolly-mammoth-alpha` / `woolly_mammoth_alpha` | H elite | Mammoth Steppe, every 10th spawn | 26–28 | Territorial herd bull: charges intruders who come close | Larger, darker, scarred |
| 4 | `woolly-rhino` / `woolly_rhino` | P | Frozen Desert · Frost Moraine (off the road) | 24–27 | Territorial, solitary or a pair: short aggro radius, horn toss and a telegraphed charge | Quadruped rhinocerotid, fur |
| 5 | `dire-wolf` / `dire_wolf` | P | Frozen Desert · Wolf Hollow (clearing away from the road) | 22–25 | Territorial pack of 3: bite, low leg bite and a lunge | Quadruped canid, fur |
| 6 | `megalania` / `megalania` | P | Scorched Lands · Basalt Ledges; Bandit City · Outskirt Rocks | 21–25 | Territorial ambusher: bite and a short rush, leashes back to its rocks | Sprawling monitor lizard, osteoderm scales |
| 7 | `fauna_gobekko_a` | A | Sand Desert, Scorched Lands, Bandit City | — | Small gecko darting between rocks; flees the player at 3 m | Ambient tetrapod |
| 8 | `fauna_dicrostonyx_a` | A | Frozen Desert | — | Collared lemming in small groups; flees at 4 m | Ambient tetrapod (mammal) |
| 9 | `fauna_argentavis_a` | A | Scorched Lands, Bandit City, Sand Desert | — | Giant teratorn scavenger circling high, sometimes landing on open ground | Ambient bird |

Next stage (not built here, see "Deferred"): `psittacosaurus` (trail forests,
passive biped herd), `noasaurus` (trail forests, small predator), `smilodon`
(Scorched Lands / Trail Forest 5 ambush predator).

### Authoritative numbers (proposed)

Speeds are authoritative step sizes at 20 ticks per second; the factory template
uses the same values (mm/s = step cm × 200) so stance feet do not slide.

| Species | Walk / run step cm | Charge step cm | Body half length × width cm | HP (region) | XP (region) | Attack clips (contact frame @30 Hz) |
|---|---|---|---|---|---|---|
| protoceratops | 5 / 13 | — | 100 × 34 | 300 | 140 | `Attack` (9) |
| oviraptor | 7 / 19 | — | 90 × 24 | 190 | 120 | `Attack` (7), `AttackLow` (9) |
| woolly-mammoth | 6 / 14 | — | 270 × 110 | 1100 | 360 | `Attack` (12) |
| woolly-mammoth-alpha | 6 / 15 | 30 | 310 × 125 | 2200 | 900 | `Attack` (13), `Windup`, `Charge` |
| woolly-rhino | 6 / 16 | 32 | 185 × 70 | 760 | 320 | `Attack` (10), `Windup`, `Charge` |
| dire-wolf | 9 / 25 | 36 | 85 × 24 | 260 | 150 | `Attack` (7), `AttackLow` (8), `Windup`, `Charge` |
| megalania | 5 / 15 | 28 | 260 × 55 | 620 | 260 | `Attack` (8), `Windup`, `Charge` |

All species also carry `Idle`, `Walk`, `Run`, `LookAround`, `Alert`, `Feed`,
`Hit` and `Death`.

### Loot (existing resources only)

| Species | Materials |
|---|---|
| protoceratops | `dinosaur_hide`, `animal_bone`, `osteoderm_fragment` (frill bone), rare `rare_fossil` |
| oviraptor | `theropod_feather`, `shell_fragment` (egg shell), `animal_bone` |
| woolly-mammoth | `megatherium_hide` (thick fur hide), `animal_bone`, rare `rare_fossil` (ivory) |
| woolly-mammoth-alpha | as the herd, plus `ancestral_relic` at a low chance |
| woolly-rhino | `megatherium_hide`, `osteoderm_fragment` (horn keratin), `animal_bone` |
| dire-wolf | `predator_tooth`, `capybara_pelt` (pelt), `animal_bone` |
| megalania | `dinosaur_hide`, `osteoderm_fragment`, `predator_tooth` |

### Roadside placement rules

- Client worn trails run from each region's default spawn to its passages
  (`world_layout/geometry.rs`). Grazing herds sit 18–30 m beside those routes so
  riders see them without riding through them. Their alarm radius is below the
  offset, so passing riders do not start a fight.
- Predators sit at clearings at least 35 m from any route, with aggro radii at
  most 11 m, so the main routes stay passable.
- Trail forests gain roadside herds of existing passive and defensive species
  (no new predator on a road).
- Ambient animals are client-only and never block or reward anything.

## Production

- Generator: `tools/assets/generators/creature_realism/wildlife/` — the Raptor
  Creature Realism method (closed quad-flow cage, Catmull-Clark sculpt, 3D
  eyes, multi-zone biological shading, 2048 px bake, semantic weights, LOD0–LOD2)
  generalised to parametric body plans, so one module set serves ceratopsians,
  proboscideans, rhinos, canids, monitor lizards and feathered bipeds. Rigs and
  clips reuse the Prehistoric Wildlife rig contract (`paleo_family.parents`) and
  its planted-foot clip library (`paleo/motion.py`).
- Recipes: `asset_source/creatures/<asset id>.json`, written from
  `frontier_fauna_family.parked_recipe(key)` once a species passes review; family
  table `tools/assets/generators/frontier_fauna_family.py`.
- Content: `tools/world/generate_frontier_fauna.py` is the only writer of the new
  species, territories, fauna spawn pads and map places in region files, and of
  `side_seamless_fauna.json` (source `tools/world/frontier_fauna_quests.json`).
  It is idempotent; replay it after merges.

## Hold: no species ships without its model

Coordinator decision of 2026-12-09, recorded as decision 8 of ADR-0069: no
stand-ins and no placeholder boxes. A release unit ships only when every one of
its forms has a published model in `assets/registry.json`. The generator reads
the registry on each replay.

| Release unit | Forms (model asset) | State | Side quests held with it |
|---|---|---|---|
| protoceratops | `protoceratops` | held: model rejected on review | `side_fauna_dune_flats`, `side_fauna_desert_hunt` |
| oviraptor | `oviraptor` | held: no model built | the same Dune Flats chain |
| woolly mammoth | `woolly_mammoth`, `woolly_mammoth_alpha` | held: no model built | `side_fauna_mammoth_steppe`, `side_fauna_mammoth_hunt`, `side_fauna_mammoth_alpha` |
| woolly rhino | `woolly_rhino` | held: no model built | `side_fauna_mammoth_steppe`, `side_fauna_frost_predators` |
| dire wolf | `dire_wolf` | held: no model built | `side_fauna_mammoth_steppe`, `side_fauna_frost_predators` |
| megalania | `megalania` | held: no model built | `side_fauna_basalt_ledges`, `side_fauna_outskirt_rocks` |

A quest is held while any of its objectives or waypoints names a held id, or
while one of its prerequisites is held. The Mammoth Steppe survey names all
three Frozen Desert habitats, so the whole Frozen Desert chain needs the mammoth,
the rhino and the wolf. The Dune Flats chain needs both desert species. The two
megalania quests need only megalania.

**Shipping now:** the three ambient animals, the five trail-forest roadside herds
of existing species, and `side_fauna_roadside_herds`.

**To release a unit:**

1. Publish its models: write `asset_source/creatures/<id>.json` from
   `frontier_fauna_family.parked_recipe(key)`, then run `cli.py build <id>`.
2. Replay `python3 tools/world/generate_frontier_fauna.py`.
3. Run `scripts/refresh-content-catalog.py`, `scripts/refresh-backend-manifest.py`
   and `scripts/chronicles-catalog-report.py`.
4. Bump the revisions for the release.

Release units in `FRONTIER_FAUNA_ORDER` order, so that shipped ordinals never
move (C007).

## Deferred

Status and reasons are recorded in [ADR-0069](../decisions/ADR-0069-frontier-fauna-library.md#status-at-handoff-2026-12-09).

- **Creature Realism models of the seven authoritative forms**, which keep the six
  units held (see "Hold"). The generator is committed as work in progress; none
  is published. The first full protoceratops build was rejected on review
  (frill, beak, limb roots, stretch gate, accessory UVs).
- **Client presentation per published species:** `wildlife_size()` in
  `game/roster/mesh_lod.rs`, the rig family in `assets/presentation/living.json`,
  the Auto-Farm radar name and icon (`game/autofarm/radar.rs`,
  `tools/assets/previews/render_icons.py`), and 16-view evidence sheets.
- **Body capsules and footprints** (`TODO(p06 ...)` in the content generator):
  refit with `tools/assets/previews/fit_body_capsules.py` once each asset is
  registered.
- **Next species:** `psittacosaurus`, `noasaurus`, `smilodon`.
- **Balance:** a measured playtest at levels 18–28 (HP, damage, XP, cadence, loot).
