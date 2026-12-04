# ADR-0042: Prehistoric Wildlife — ten species, habitats and dinosaur materials

- **Status:** Proposed. Requested by the owner on 2026-12-03 (WILDLIFE01–03). Targeted core and backend content checks; nothing is deployed.
- **Date:** 2026-12-03
- **Extends:** the colossal wildlife rules (GAME-DESIGN, catalog revision 13), ADR-0035 (individual genetics), ADR-0037 (NPC commerce), ADR-0038 (crafting core), ADR-0041 (life and justice). Region catalog revision 15 → 16, backend catalog revision 10 → 11. Wire version unchanged.

## Context

The frontier had nine authoritative wild species and two titans. Each region had one or two hunts per level band, so every explorer between the capybara and the titans farmed the same few animals. The owner asked for ten new prehistoric species from South America. Each needs its own habitat, temperament, level band and loot. Their materials must feed the crafting core and the Resource Market without a new economy, coin or combat system. The Tyrannosaurus Rex stays the only apex titan.

## Decision

1. **Ten species and one elite form, append-only.** Each species is a region form in its region's catalog. It uses the existing temperaments (Passive, Defensive, Territorial), `FaunaAttack`, `FaunaCharge` and colossal contact. Public ordinals 28–38 follow the titans in region order: gasparinisaura, jakapil, buitreraptor, mussaurus (Outer Forest); bauruemys, campinasuchus, austroraptor (River Basin); stegouros, secernosaurus, aucasaurus and aucasaurus-alpha (Ancient Highlands). No existing ordinal or identifier changes (C007).
2. **Habitats.** Each species lives in a named exclusive territory with a herd-home pad and an atlas place. Fern Grove is the exception: two species share it.

   | Region | Habitat | Residents | Respawn after the corpse clears |
   |---|---|---|---|
   | Outer Forest | Fern Grove | 3 Gasparinisaura, 2 Jakapil | 16 s, 24 s |
   | Outer Forest | Conifer Vale | 3 Mussaurus | 32 s |
   | Outer Forest | Dense Forest Corridor | 2 Buitreraptor (a pair) | 31 s |
   | River Basin | Primordial Marsh | 3 Bauruemys | 28 s |
   | River Basin | Dry Banks | 3 Campinasuchus | 32 s |
   | River Basin | Riparian Woods | 2 Austroraptor | 41 s |
   | Ancient Highlands | Fossil Slopes | 2 Stegouros | 45 s |
   | Ancient Highlands | Highland Vale | 3 Secernosaurus | 45 s |
   | Ancient Highlands | Predator Clearing | 1 Aucasaurus | 70 s |

   `MAX_TERRITORIES` per region grows from 4 to 8 so that every region has room for its habitats; Outer Forest now uses all eight species slots. The validator is unchanged. It still rejects a habitat that overlaps another one, leaves the region, meets an obstacle, or has a strike or charge reach that covers an arrival pad or a passage.
3. **The Alpha Aucasaurus is an elite form, not a second apex.** Every third spawn of the Predator Clearing is the Alpha, chosen by `elite_every_spawns` and never by genes. It has levels 20–23, 820 HP and a stronger bite, sweep and charge. It stays below the Tyrannosaurus Rex (1,250 HP, its own clearing and the Awakening event).
4. **Genetics through the Genetic Core.** Every species has a `wildlife` genetics profile with a uniform level band and a defense value. Wild individuals roll the same genes, generations and `effective_stats` as every other species. There is no per-species generator. Visual variants follow the spawn lifetime (the titan-skin generation cycle). They never follow genes or stats, so a variant never reveals strength.
5. **Five raw materials** (`Resource`, stackable to 50, raw, from hunting):

   | Item | Base value | Main sources |
   |---|---:|---|
   | `dinosaur_hide` | 14 | Gasparinisaura, Mussaurus, Campinasuchus, Secernosaurus, Aucasaurus |
   | `osteoderm_fragment` | 12 | Jakapil, Stegouros |
   | `theropod_feather` | 15 | Buitreraptor, Austroraptor |
   | `shell_fragment` | 11 | Bauruemys |
   | `predator_tooth` | 22 | Buitreraptor (rare), Campinasuchus, Austroraptor, Aucasaurus |

   Every species has its own weighted loot table with `animal_bone` as the common fallback. The Alpha's spoils guarantee two teeth and may yield a `rare_fossil`. The ground-loot chances are 25–50 % by species and 80 % for the Alpha. Wild residents award experience only, never tokens or Tupi Coins.
6. **Real uses through the crafting core.** Five alternative recipes reuse existing outputs. None adds a new item, so no recipe creates value at base prices (ECO03-A2):
   - **Harden Dinosaur Leather:** 3 hides make one `reinforced_leather` (Ferraria).
   - **Lash Osteoderm Plate:** 3 osteoderms and 1 fiber rope make one `reinforced_bone_plate` (Ferraria).
   - **Lash Shell Plate:** 4 shell fragments and 1 fiber rope make one `reinforced_bone_plate` (Ferraria).
   - **Stud Tooth Plate:** 2 predator teeth and 1 fiber rope make one `reinforced_bone_plate` (Ferraria).
   - **Ipê Warbow, theropod fletching:** 4 treated wood, 2 fiber rope and 4 theropod feathers make one `arco_longo_ipe` (Armeiro). This is an alternative to the existing recipe.

7. **The Resource Market buys and sells them from finite stock.** Price revision 3 adds five trades. Each opens with zero stock and a stock cap (40–100). Merchants buy below base value and sell above it, through the existing treasury. The Tupi Coin policy is unchanged.
8. **PvE only, Life Core unchanged.** Wild attacks hit the body shown in the world. A ridden dinosaur absorbs them (ADR-0041 §2). Wild residents never count as PvP, aggression or criminality.
9. **Capture and taming are future work.** Mussaurus, Secernosaurus, Stegouros, Austroraptor and Aucasaurus are the documented candidates. A future capture would turn the wild individual into a mount instance and keep its rolled genes. Nothing in this decision owns, sells or tames a wild animal.

## Presentation

The [species guide](../fauna/PREHISTORIC-WILDLIFE.md) covers the anatomy choices, the shared `paleo` model generator, rig, clips, paint variants, sounds and icons. The [evidence](../evidence/ORIGINS-PREHISTORIC-WILDLIFE.md) records the native Linux validation with two clients and the before/after frame timing. The visual cases are in the [desktop contract](../ui/DESKTOP-UI-CONTRACT.md#prehistoric-wildlife-wildlife0103-adr-0042).

## Not done

Capture, taming, breeding and ownership of the new species, and a bestiary screen are out of scope. The Austroraptor's fish diet and the Bauruemys' swimming are presentation only; the authority has no water behavior.

## Reopen when

Playtests show a level band with no fun hunt, a material that floods the market (lower its drop weight or stock), or the Alpha Aucasaurus overshadowing the Tyrannosaurus Rex.
