# Origins 0.9.2 consolidation record (2026-12-06)

Integration branch `integrate/origins-0.9.2`, cut from `origin/main` `46750dc8`. It consolidates all
open PRs (#172 through #179) and binds all 17 published ART-017 wear modules alongside the 31
hair/beard groom modules into `assets/characters/identity_human/identity.bin`.

## Merged

| Source | Content | Notes |
|---|---|---|
| #172 | Raptor anatomy refinement and BodyParts3D human study (`pr/raptor-anatomy-refinement`) | clean |
| #173 | Opt-in public player identities (`pr/player-identities`, wire 1.25, migration 0012) | clean |
| #174 | Living Skies & Lunar Frontier (`pr/living-skies`, wire 1.26, catalog 22, migration 0013, ADR-0053/0054) | clean |
| #175 | Graphics & performance refinements (`pr/graphics-performance`, client-only) | clean |
| #177 | Per-individual cosmetic mount customization (`pr/mount-customization-v2`, wire 1.27, catalog 23, migration 1016, cutover image v7, ADR-0055) | clean |
| #178 | ART-017 wear pipeline, 17 wear modules (Explorer/Hunter/Herbalist), Outfitter & Armoury buildings, 384 KiB registry ceiling (`pr/equipment-assets`) | clean |
| #179 | Living Identity Stage 2 human equipment, dyes, outfitter/armoury counters (`pr/living-equipment`, wire 1.28, catalog 24, backend manifest 15, migration 1017, ADR-0056) | doc-only conflict in `DESKTOP-UI-CONTRACT.md` resolved keeping both sections |
| #176 | Canopy-walk camera QA script (`pr/titans-assets`, `scripts/origins-canopy-walk.py`) | marked ready; syntax-checked (`py_compile`), live walk not run |

## Integration steps & collision resolutions

- **Wire versions & opcodes:** 1.25 player identities (`0x97`), 1.26 climate sync (`0x98`), 1.27 mount customization (`0x14` / `0x99` / `0x9a`, ADR-0055), 1.28 human equipment (`0x15` / `0x9b` / `0x9c`, ADR-0056, `fixtures/v1_28.hex`, `C007` updated).
- **ADR renumbering:** Human equipment renumbered from colliding `ADR-0048` (delta snapshots) to `ADR-0056`; mount customization recorded as `ADR-0055`.
- **Migrations:** Server `0012`–`0013`, backend `1016-mount-customization.sql` and `1017-explorer-outfit.sql`.
- **Explorer City layout:** `city-explorer-outfitter` placed at `(2800, -4250)` and `city-ancestral-armory` shifted to `(-2825, -4250)` so it fits cleanly between Frontier Tannery `(-3550)` and Frontier Apothecary `(-2100)` with 65 cm building clearance and 7.25 m counter spacing (`explorer_city` verified across all 21 counters).
- **Unified `identity.bin`:** Rebuilt `identity_human` with Blender 4.5.17 LTS after merging #178 + #179 so `identity.bin` anchors all 31 groom modules + all 17 wear modules together; validated `identity_human` and all 17 `wear_*` assets (`cli.py validate`), refreshed `assets/registry.json` (rev 772, `findings: []`), and baked `assets/world_mips/` (495 GLBs, 349 packed tails, 1,165 chains).
- **Counter buildings:** `city_explorer_outfitter_a` (design 33) and `city_ancestral_armory_a` (design 34, fixed two 0.0-radius crown caps to 0.008 in `armoury.py` — generator fixed, never limits) built with Blender 4.5.17 LTS and visually inspected via `cli.py preview`.

## Validation & pending items

- Full local CI mirror (`cargo fmt`, `refresh-content-catalog.py --check`, `cli.py registry --check`, `world_surfaces/bake.py --check`, `cargo metadata`, `tbg-world-core`, `tbg-world-protocol`, `tbg-world-backend`, `tbg-world-server`/`loadtest` checks), `tbg-world-client --all-targets` & `--lib` & `af01_registry_contract`, and PostgreSQL 19 integration suites (`customization_wire`, `explorer_outfit_pg`, `frontier_forge_pg`, `persistence::customization::pg_test`) run on the consolidated tree.
- Pending / not run in this consolidation: Windows builds and runtime verification, live Asset Lab / multi-client captures of worn Explorer/Hunter/Herbalist sets and cosmetic mount styles, and live execution of `scripts/origins-canopy-walk.py`. Pre-existing `backend_migrations_pg::backend_catalog_cross_validates_against_three_region_world` failure (`serra-verde` missing climate entry from #174) remains unchanged.
