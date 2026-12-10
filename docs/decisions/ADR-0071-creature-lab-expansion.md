# ADR-0071: Creature Lab Expansion — Thirty Species Enter the World

- **Status:** Proposed (all stats, levels, loot chances, spawn cadence, bodies and placements are proposed until measured and reviewed)
- **Date:** 2026-12-09
- **Stage:** Creature Lab expansion 01, game integration
- **Owner decision:** on 2026-12-09 the owner asked to rebuild the Creature Lab species that were not faithful to the real animal, to add ten more species and to implement all thirty in the game. This supersedes the earlier lab-only scope for this stage. Nothing is deployed before the 0.9.6 release.
- **Catalog revision:** `32` (`CREATURE_EXPANSION_REVISION`)
- **Wire protocol:** unchanged; the thirty forms take public ordinals `53..=82`
- **Contracts:** `C005` (content catalog), `C007` (stable wire ordinals), `C012` (authoritative combat and aggression), `C014` (asset bindings), asset contracts in `docs/assets/CONTRACTS.md`
- **Related:** [ADR-0042](ADR-0042-prehistoric-wildlife.md) (paleo pipeline), [ADR-0044](ADR-0044-dynamic-body-contact.md) (contact capsules), [ADR-0069](ADR-0069-frontier-fauna-library.md) (single-writer fauna generator and hold rule), [species notes](../creature_lab/SPECIES.md)

## Context

The Creature Lab (`tools/assets/generators/creature_lab/`) builds South American prehistoric
species on the paleo pipeline of ADR-0042: skeleton, SDF masses, sculpt, bake, three LODs, a
rig and 30 Hz clips. Until this ADR the lab was isolated: its models lived in
`assets/creature_lab/` with a registry of their own and no content definition. The lab
review rebuilt the twenty existing species against their fossil record and added ten more.
The owner then asked for all thirty in the game.

The world already has a pattern for adding fauna without hand-editing region files:
ADR-0069's single-writer generator with a hold rule. This ADR reuses that pattern.

## Decision

1. **Thirty authoritative species**, one habitat each, in ten existing regions. The server
   owns position, combat, experience and loot, as for every other species.

   | Ordinal | Content id | Region · habitat | Levels | Temperament | Count | HP | Damage | XP |
   |---|---|---|---|---|---|---|---|---|
| 53 | `protypotherium` | Sproutwood Trail · Burrow Flats | 3–5 | passive | 5 | 26 | — | 20 |
| 54 | `ubirajara` | Sproutwood Trail · Ribbon Thicket | 3–5 | passive | 4 | 24 | — | 22 |
| 55 | `chilesaurus` | Sproutwood Trail · Fern Hollow | 3–5 | passive | 4 | 62 | — | 32 |
| 56 | `noasaurus` | Sproutwood Trail · Claw Scrub | 4–6 | territorial | 3 | 88 | 12 | 52 |
| 57 | `talenkauen` | Mistbark Grove · Talenkauen Glade | 6–8 | defensive | 4 | 175 | 14 | 82 |
| 58 | `protocyon` | Mistbark Grove · Pack Run | 7–9 | territorial | 3 | 120 | 15 | 76 |
| 59 | `borhyaena` | Mistbark Grove · Bone Hollow | 7–9 | territorial | 2 | 170 | 19 | 90 |
| 60 | `hippidion` | Vinecanopy Wilds · Horse Plain | 9–11 | passive | 5 | 160 | — | 72 |
| 61 | `macrauchenia` | Vinecanopy Wilds · Longneck Browse | 9–12 | passive | 3 | 300 | — | 125 |
| 62 | `unenlagia` | Vinecanopy Wilds · Half-Bird Rise | 9–12 | territorial | 3 | 230 | 21 | 112 |
| 63 | `thylacosmilus` | Vinecanopy Wilds · Sabre Thicket | 10–13 | territorial | 2 | 255 | 27 | 128 |
| 64 | `dinodontosaurus` | Fangshade Deepwood · Tusk Wallow | 13–15 | defensive | 4 | 430 | 23 | 165 |
| 65 | `herrerasaurus` | Fangshade Deepwood · Dawn Hunters | 13–16 | territorial | 3 | 380 | 30 | 172 |
| 66 | `pampaphoneus` | Fangshade Deepwood · Pampa Lair | 14–17 | territorial | 2 | 480 | 34 | 198 |
| 67 | `prestosuchus` | Fangshade Deepwood · Ruler's Ridge | 15–18 | territorial | 2 | 570 | 39 | 228 |
| 68 | `saltasaurus` | Primeval Canopy · Armored Grove | 18–21 | defensive | 2 | 1300 | 42 | 420 |
| 69 | `skorpiovenator` | Primeval Canopy · Scorpion Gully | 18–21 | territorial, charges | 2 | 900 | 48 | 335 |
| 70 | `glyptodon` | Sunscorch Dunes · Shell Flats | 18–21 | passive | 3 | 950 | — | 300 |
| 71 | `doedicurus` | Sunscorch Dunes · Mace Hollow | 20–23 | defensive | 2 | 1050 | 48 | 345 |
| 72 | `tupandactylus` | River Basin · Crest Bank | 5–8 | passive | 4 | 60 | — | 45 |
| 73 | `stupendemys` | River Basin · Giant Shallows | 6–9 | passive | 2 | 280 | — | 72 |
| 74 | `prionosuchus` | River Basin · Sawsnout Reach | 10–14 | territorial | 2 | 300 | 28 | 122 |
| 75 | `purussaurus` | River Basin · Great Caiman Deep | 14–18 | territorial | 1 | 1100 | 55 | 320 |
| 76 | `brachytrachelopan` | Ancient Highlands · Low Browse | 12–16 | passive | 2 | 720 | — | 185 |
| 77 | `amargasaurus` | Ancient Highlands · Spine Vale | 14–18 | defensive | 2 | 780 | 34 | 205 |
| 78 | `maip` | Ancient Highlands · Shadow Ridge | 17–21 | territorial, charges | 1 | 1000 | 50 | 305 |
| 79 | `arctotherium` | Frostbite Wastes · Bear Ledge | 24–27 | territorial, charges | 2 | 1150 | 62 | 435 |
| 80 | `notiomastodon` | Scorched Badlands · Mastodon Wash | 22–25 | defensive | 3 | 1500 | 55 | 470 |
| 81 | `smilodon-populator` | Scorched Badlands · Sabertooth Rocks | 22–25 | territorial, charges | 2 | 830 | 58 | 332 |
| 82 | `giganotosaurus` | Scorched Badlands · Giant's Reach | 24–27 | territorial, charges | 1 | 1900 | 90 | 720 |

   No species has an elite form, and no quest references them.

2. **The lab becomes a factory template family.** `creature_lab.family.TEMPLATES` joins
   `factory/templates.py` and `creature_lab.BUILDERS` joins `generators/blender_entry.py`.
   `family.published_recipe(key)` writes `asset_source/creatures/<key>.json`; it carries only
   the template, the seed and the content binding, and resolves to the same sections the lab
   builds from, so the published model is the lab model. Models publish through
   `python3 tools/assets/cli.py build <key>` into `assets/creatures/<key>/` with
   `visual_review: pending`. The lab's additive hooks in `paleo/shading.py` and
   `paleo/motion.py` run only for a spec with a `hide`; no earlier species has one.

3. **One writer.** `tools/world/generate_creature_expansion.py` owns the species rows,
   territories, `herd_home` pads and map places in `content/regions/*.json`, and the rows in
   `genetics.json`, `physics/bodies.json`, `ground-loot.json`, `backend/creatures` and
   `backend/loot_tables`. It removes its rows by id and inserts them again before the rows
   ADR-0069 owns, so the two generators can be replayed in either order.

4. **Hold and first release.** As in ADR-0069 a species ships only when its model is in
   `assets/registry.json` and binds its content id. The Asset Factory in turn publishes a
   model only when its definition exists (C014-I06). The first release therefore runs the
   generator once with `--stage <keys|all>`, publishes the models, and from then on replays
   the generator without the flag.

5. **Ordinals (C007).** `CREATURE_EXPANSION_ORDER` in `tbg-world-core` fixes the public order
   of the thirty forms at `53..=82`, after the bandits. No ADR-0069 form had shipped, so the
   Frontier Fauna Library now appends after this block and no released ordinal moved. All
   thirty release together; a later partial replay must keep that order.

6. **Combat (C012).** Nine species have no attack clip and are passive: they flee. Six are
   defensive and answer a strike. Fifteen are territorial; five of those charge
   (`skorpiovenator`, `maip`, `arctotherium`, `smilodon-populator`, `giganotosaurus`), because
   only their models carry the windup and charge clips. Every strike is a plain reach attack:
   no species uses the planted colossal contact, whose client clips are bound to two fixed
   assets. Walk and run steps equal the models' locomotion speeds.

7. **Placement (C005).** Checked by the generator and by
   `adr0071_creature_expansion_contract.rs` with the real `NavGrid`:

   - herds sit at least 18 m from the worn-trail routes;
   - predators sit at least 35 m from them. In River Basin and Ancient Highlands, whose roads
     already pass 20 m from predators, the rule is that habitat plus aggro plus 3 m stays off
     the route, and never less than 18 m;
   - no predator aggroes beyond 11 m, and its habitat plus aggro plus 3 m reaches no other home;
   - no home sits inside that radius of a predator that already lives in the region;
   - no habitat overlaps another one, including the six held ADR-0069 habitats, and each
     region keeps room for its held ADR-0069 species within the caps of eight.

   The positions come from a constraint search and are frozen in the generator.

8. **Bodies (ADR-0044).** `tools/assets/previews/body_extents.py` measures each published
   model, `fit_body_capsules.py` fits the capsules, and
   `tools/world/creature_expansion_bodies.py` derives the footprint and the body half extents
   into `tools/world/creature_expansion_bodies.json`.

9. **Loot.** Existing resources only (hides, bones, feathers, osteoderms, shells, teeth and a
   small rare-fossil chance on the large species). No new item.

10. **Client presentation.** Names in `pt-BR` and `en-US`
    (`i18n/creature_expansion.rs`), Auto-Farm portraits and labels, a living profile per rig
    in `assets/presentation/living.json`, projected LOD sizes, and a procedural voice per
    species planned from an existing species' cue set (`creature_profiles.json`).

11. **Catalog capacity.** Two load-time bounds of the content loader did not hold thirty more
    species and are raised: `MAX_BODIES` from 64 to 128 (`content/physics.rs`, 82 bodies after
    this decision, 88 once the held ADR-0069 species ship) and `MAX_WILDLIFE` from 48 to 96
    (`content/genetics.rs`, 60 wild genetics rows, 66 with ADR-0069). Both only bound the
    number of rows the loader accepts from the shipped catalog. No per-region cap changes:
    eight species and eight territories per region still hold.

## Deferred

- **Balance.** Every number is proposed from regional neighbours and body mass. It needs a
  measured playtest.
- **Visual review.** The owner has not approved the models; every entry stays
  `visual_review: pending`. Known approximations are listed in
  [SPECIES.md](../creature_lab/SPECIES.md).
- **Elites, alphas and quests** for the thirty species.
- **Habitat dressing.** The new territories use no `HabitatKind` dressing.
- **Skin variants.** The lab's second coat per species is not wired into
  `assets/creatures/titan_skins.json`.

## Consequences

- Ten regions gain one to four habitats. Trail forests 2 and 4, River Basin and Ancient
  Highlands reach the cap of eight species.
- The public definition count grows from 52 to 82 without a wire version change. A client
  older than revision 32 does not know the new ordinals, so server and client ship together.
- `assets/registry.json` gains thirty creature entries.
